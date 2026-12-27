//! Cuts a model into parts, so that a program can change what flows from one part to the next.
//! An ONNX file is a protobuf message. Only the few fields that matter here are read; all others
//! are copied as they are.
use anyhow::{Result, bail, ensure};
use std::collections::{HashMap, HashSet};

/// The fields of ModelProto, GraphProto, NodeProto and AttributeProto that are needed.
const GRAPH: u64 = 7;
const NODE: u64 = 1;
const NAME: u64 = 2;
const WEIGHT: u64 = 5;
const INPUT: u64 = 11;
const OUTPUT: u64 = 12;
const FLOAT: u64 = 1;

struct Field<'a> {
    id: u64,
    /// With its head, to be copied.
    whole: &'a [u8],
    body: &'a [u8],
}

fn number(b: &[u8], at: &mut usize) -> Result<u64> {
    let mut n = 0u64;
    for shift in (0..64).step_by(7) {
        let Some(c) = b.get(*at) else { bail!("the model file ends too early") };
        *at += 1;
        n |= u64::from(c & 127) << shift;
        if *c < 128 {
            return Ok(n);
        }
    }
    bail!("the model file is damaged")
}

fn fields(b: &[u8]) -> Result<Vec<Field<'_>>> {
    let (mut at, mut out) = (0, vec![]);
    while at < b.len() {
        let start = at;
        let key = number(b, &mut at)?;
        let mut from = at;
        match key & 7 {
            0 => drop(number(b, &mut at)?),
            1 => at += 8,
            2 => {
                let n = number(b, &mut at)? as usize;
                from = at;
                at = at.saturating_add(n);
            }
            5 => at += 4,
            _ => bail!("the model file is damaged"),
        }
        ensure!(at <= b.len(), "the model file ends too early");
        out.push(Field { id: key >> 3, whole: &b[start..at], body: &b[from..at] });
    }
    Ok(out)
}

fn text(b: &[u8]) -> &str {
    std::str::from_utf8(b).unwrap_or("")
}

fn put_number(out: &mut Vec<u8>, mut n: u64) {
    while n > 127 {
        out.push((n & 127) as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}

fn put(out: &mut Vec<u8>, id: u64, body: &[u8]) {
    put_number(out, id << 3 | 2);
    put_number(out, body.len() as u64);
    out.extend_from_slice(body);
}

/// A tensor of floats with so many dimensions of any size; 0 = nobody knows how many.
fn tensor(name: &str, rank: usize) -> Vec<u8> {
    let mut kind = vec![];
    put_number(&mut kind, 1 << 3);
    put_number(&mut kind, FLOAT);
    if rank > 0 {
        let mut shape = vec![];
        for i in 0..rank {
            let mut dim = vec![];
            put(&mut dim, 2, format!("{name}_{i}").as_bytes());
            put(&mut shape, 1, &dim);
        }
        put(&mut kind, 2, &shape);
    }
    let (mut typed, mut out) = (vec![], vec![]);
    put(&mut typed, 1, &kind);
    put(&mut out, 1, name.as_bytes());
    put(&mut out, 2, &typed);
    out
}

struct Node<'a> {
    whole: &'a [u8],
    needs: Vec<&'a str>,
    makes: Vec<&'a str>,
}

/// Everything a step reads, also in the graphs inside it.
fn needs<'a>(node: &[Field<'a>], out: &mut Vec<&'a str>) -> Result<()> {
    out.extend(node.iter().filter(|f| f.id == 1).map(|f| text(f.body)));
    for a in node.iter().filter(|f| f.id == 5) {
        for g in fields(a.body)?.iter().filter(|f| f.id == 6 || f.id == 11) {
            for n in fields(g.body)?.iter().filter(|f| f.id == NODE) {
                needs(&fields(n.body)?, out)?;
            }
        }
    }
    Ok(())
}

/// The part of a model that makes "outputs" from its own inputs and from "inputs": (name, number of
/// dimensions), which other parts make. None if the model has no such places.
pub fn cut(model: &[u8], inputs: &[(&str, usize)], outputs: &[&str]) -> Result<Option<Vec<u8>>> {
    let all = fields(model)?;
    let Some(graph) = all.iter().find(|f| f.id == GRAPH) else { bail!("this is no model") };
    let parts = fields(graph.body)?;
    let mut nodes = vec![];
    for f in parts.iter().filter(|f| f.id == NODE) {
        let inside = fields(f.body)?;
        let mut from = vec![];
        needs(&inside, &mut from)?;
        nodes.push(Node { whole: f.whole, needs: from, makes: inside.iter().filter(|f| f.id == 2).map(|f| text(f.body)).collect() });
    }
    let maker: HashMap<&str, usize> = nodes.iter().enumerate().flat_map(|(i, n)| n.makes.iter().map(move |m| (*m, i))).collect();
    if !inputs.iter().map(|i| i.0).chain(outputs.iter().copied()).all(|n| maker.contains_key(n)) {
        return Ok(None);
    }
    // backwards from what is wanted
    let mut wanted: HashSet<&str> = HashSet::new();
    let mut kept = vec![false; nodes.len()];
    let mut open: Vec<&str> = outputs.to_vec();
    while let Some(name) = open.pop() {
        if !wanted.insert(name) || inputs.iter().any(|i| i.0 == name) {
            continue;
        }
        if let Some(i) = maker.get(name).filter(|i| !kept[**i]) {
            kept[*i] = true;
            open.extend(nodes[*i].needs.iter().filter(|n| !n.is_empty()));
        }
    }
    let named = |f: &Field, id: u64| -> Result<bool> { Ok(fields(f.body)?.iter().find(|x| x.id == id).is_some_and(|x| wanted.contains(text(x.body)))) };
    let mut out = vec![];
    for (n, _) in nodes.iter().zip(&kept).filter(|x| *x.1) {
        out.extend_from_slice(n.whole);
    }
    for f in &parts {
        let keep = match f.id {
            NAME => true,
            // the name of a weight is its field 8, the name of an input its field 1
            WEIGHT => named(f, 8)?,
            INPUT => named(f, 1)?,
            _ => false,
        };
        if keep {
            out.extend_from_slice(f.whole);
        }
    }
    for (name, rank) in inputs.iter().filter(|i| wanted.contains(i.0)) {
        put(&mut out, INPUT, &tensor(name, *rank));
    }
    for name in outputs {
        put(&mut out, OUTPUT, &tensor(name, 0));
    }
    let mut whole = vec![];
    for f in all.iter().filter(|f| f.id != GRAPH) {
        whole.extend_from_slice(f.whole);
    }
    put(&mut whole, GRAPH, &out);
    Ok(Some(whole))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(parts: &[(u64, &[u8])]) -> Vec<u8> {
        let mut out = vec![];
        for (id, b) in parts {
            put(&mut out, *id, b);
        }
        out
    }

    /// x -> (a: one) -> m -> (b: two) -> y; "one" and "two" are weights, and "c" makes something else.
    fn model() -> Vec<u8> {
        let node = |name: &str, from: [&str; 2], to: &str| message(&[(1, from[0].as_bytes()), (1, from[1].as_bytes()), (2, to.as_bytes()), (3, name.as_bytes())]);
        let named = |id: u64, n: &str| message(&[(id, n.as_bytes())]);
        let graph = message(&[
            (NODE, &node("a", ["x", "one"], "m")),
            (NODE, &node("b", ["m", "two"], "y")),
            (NODE, &node("c", ["m", "one"], "z")),
            (NAME, b"g"),
            (WEIGHT, &named(8, "one")),
            (WEIGHT, &named(8, "two")),
            (INPUT, &named(1, "x")),
            (OUTPUT, &named(1, "y")),
        ]);
        message(&[(2, b"maker"), (GRAPH, &graph)])
    }

    /// The names of the steps, weights, inputs and outputs.
    fn names(model: &[u8]) -> [Vec<String>; 4] {
        let all = fields(model).unwrap();
        let graph = fields(all.iter().find(|f| f.id == GRAPH).unwrap().body).unwrap();
        [(NODE, 3), (WEIGHT, 8), (INPUT, 1), (OUTPUT, 1)].map(|(id, name)| {
            let named = |f: &Field| fields(f.body).unwrap().iter().find(|x| x.id == name).map(|x| text(x.body).to_string()).unwrap();
            graph.iter().filter(|f| f.id == id).map(named).collect()
        })
    }

    #[test]
    fn every_part_has_what_it_needs_and_nothing_else() {
        let m = model();
        let first = cut(&m, &[], &["m"]).unwrap().unwrap();
        assert_eq!(names(&first), [vec!["a"], vec!["one"], vec!["x"], vec!["m"]].map(|v| v.into_iter().map(String::from).collect::<Vec<_>>()));
        let second = cut(&m, &[("m", 2)], &["y"]).unwrap().unwrap();
        assert_eq!(names(&second), [vec!["b"], vec!["two"], vec!["m"], vec!["y"]].map(|v| v.into_iter().map(String::from).collect::<Vec<_>>()));
        assert_eq!(text(fields(&second).unwrap()[0].body), "maker");
    }

    #[test]
    fn another_model_is_not_cut_and_a_damaged_one_is_an_error() {
        assert!(cut(&model(), &[("melody", 2)], &["y"]).unwrap().is_none());
        let m = model();
        assert!(cut(&m[..m.len() - 3], &[], &["m"]).is_err());
    }
}
