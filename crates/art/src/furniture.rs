//! What stands in a room, behind the people. The floor line is y = 0.
use crate::gfx::*;

const WOOD: u32 = 0x9a6b45;

/// "x": the middle; "old": from the time before electricity.
pub fn draw(g: &Pen, room: &str, x: f32, old: bool, t: f32) {
    g.at(x, 0.0, 0.0, 1.0, 1.0, |g| match room {
        "kitchen" => kitchen(g, old, t),
        "bedroom" => bed(g, old),
        "living" => sofa(g, old),
        "bath" => bath(g, old),
        "office" => desk(g, old),
        "cafe" => table(g, t),
        "class" => desks(g),
        _ => {}
    });
}

/// A round table for two, with something hot on it.
fn table(g: &Pen, t: f32) {
    g.shape(&rect(-13.0, -150.0, 26.0, 142.0), WOOD);
    g.shape(&rrect(-66.0, -14.0, 132.0, 18.0, 8.0), WOOD);
    g.shape(&poly(&[(-150.0, -168.0), (150.0, -168.0), (164.0, -96.0), (110.0, -118.0), (56.0, -92.0), (0.0, -116.0), (-56.0, -92.0), (-110.0, -118.0), (-164.0, -96.0)]), CREAM);
    g.shape(&rrect(-158.0, -182.0, 316.0, 22.0, 10.0), 0xfaf3e0);
    g.shape(&oval(-78.0, -188.0, 52.0, 10.0), 0xffffff);
    g.shape(&oval(-78.0, -204.0, 30.0, 16.0), 0xd98a4a);
    g.shape(&rrect(54.0, -232.0, 46.0, 50.0, 9.0), RED);
    g.line(&oval(106.0, -208.0, 12.0, 14.0), INK, 6.0);
    for i in 0..2 {
        let x = 68.0 + i as f32 * 20.0;
        let k = (t * 0.6 + i as f32 * 0.4) % 1.0;
        g.linea(&curve(&[(x, -240.0 - k * 26.0), (x + 9.0, -256.0 - k * 26.0), (x - 4.0, -272.0 - k * 26.0), (x + 6.0, -288.0 - k * 26.0)], false), 0xffffff, 5.0, 0.6 * (1.0 - k));
    }
    g.shape(&rrect(-13.0, -238.0, 24.0, 56.0, 5.0), 0x7fae72);
    g.shape(&oval(-1.0, -256.0, 20.0, 20.0), 0xe58a7b);
}

/// The first row of a school.
fn desks(g: &Pen) {
    g.shape(&rect(-150.0, -178.0, 300.0, 22.0), WOOD);
    g.shape(&rect(-132.0, -156.0, 264.0, 60.0), dark(WOOD, 0.18));
    legs(g, &[-126.0, 126.0], 98.0, dark(WOOD, 0.3));
    for (i, c) in [RED, 0x3f7fa8, 0xe9b44c].iter().enumerate() {
        g.shape(&rrect(-118.0 + i as f32 * 5.0, -198.0 - i as f32 * 19.0, 104.0, 19.0, 4.0), *c);
    }
    g.shape(&oval(66.0, -200.0, 25.0, 24.0), 0xd9423a);
    g.seg((66.0, -222.0), (74.0, -238.0), INK, 5.0);
    g.fill(&oval(86.0, -236.0, 12.0, 6.0), 0x6da34d);
}

fn legs(g: &Pen, xs: &[f32], h: f32, c: u32) {
    for x in xs {
        g.shape(&rect(x - 8.0, -h, 16.0, h), c);
    }
}

fn kitchen(g: &Pen, old: bool, t: f32) {
    // fridge, or an icebox of wood
    let c = if old { 0xa9743f } else { 0xcfe3dc };
    g.shape(&rrect(-262.0, -440.0, 176.0, 436.0, if old { 6.0 } else { 26.0 }), c);
    g.line(&rect(-262.0, if old { -230.0 } else { -300.0 }, 176.0, 3.0), dark(c, 0.35), 5.0);
    for y in if old { [-340.0, -120.0] } else { [-380.0, -220.0] } {
        g.shape(&rrect(-112.0, y - 34.0, 13.0, 68.0, 6.0), if old { 0xe0b04a } else { 0x8d9a98 });
    }
    if old {
        for y in [-424.0, -214.0] {
            g.line(&rect(-248.0, y, 130.0, if y < -300.0 { 178.0 } else { 190.0 }), dark(c, 0.25), 5.0);
        }
    } else {
        g.fill(&rect(-232.0, -262.0, 50.0, 40.0), 0xf6c667);
        g.fill(&oval(-207.0, -264.0, 7.0, 7.0), RED);
        g.fill(&rect(-216.0, -196.0, 44.0, 54.0), CREAM);
    }
    // counter with a stove
    g.shape(&rect(-74.0, -196.0, 340.0, 192.0), if old { 0xb98a58 } else { 0xf0e2c6 });
    let base = if old { 0xb98a58 } else { 0xf0e2c6 };
    for i in 0..2 {
        let dx = -62.0 + i as f32 * 84.0;
        g.line(&rrect(dx, -172.0, 72.0, 150.0, 6.0), dark(base, 0.22), 5.0);
        g.shape(&oval(dx + if i == 0 { 60.0 } else { 12.0 }, -98.0, 6.0, 6.0), 0x8a5a3b);
    }
    g.shape(&rrect(108.0, -186.0, 146.0, 178.0, 8.0), 0x4b4a55);
    g.shape(&rrect(126.0, -132.0, 110.0, 84.0, 10.0), if old { 0x2c2a33 } else { 0x7a7f92 });
    if old {
        let k = 0.8 + 0.2 * (t * 9.0).sin();
        g.glow(181.0, -84.0, 70.0 * k, 0xff9a3d, 0.7);
    }
    for i in 0..4 {
        g.fill(&oval(136.0 + i as f32 * 30.0, -160.0, 8.0, 8.0), CREAM);
    }
    g.shape(&rrect(-88.0, -214.0, 366.0, 24.0, 6.0), 0x8a5a3b);
    // a pan on the stove, a tap at the sink
    g.limb(&poly_line(&[(222.0, -238.0), (286.0, -252.0)]), 0x3a3338, 12.0);
    g.shape(&rrect(128.0, -248.0, 100.0, 34.0, 10.0), 0x5b5f6b);
    if !old {
        g.limb(&curve(&[(-10.0, -214.0), (-10.0, -276.0), (20.0, -294.0), (44.0, -270.0)], false), 0xa7b0b5, 13.0);
    }
}

fn bed(g: &Pen, old: bool) {
    let frame = if old { 0x7a5238 } else { WOOD };
    legs(g, &[-232.0, 232.0], 60.0, frame);
    g.shape(&rrect(-256.0, -340.0, 512.0, 250.0, 40.0), frame);
    g.line(&rrect(-226.0, -312.0, 452.0, 180.0, 26.0), dark(frame, 0.24), 6.0);
    for m in [-1.0f32, 1.0] {
        g.at(m * 118.0, -214.0, m * 3.0, 1.0, 1.0, |g| g.shape(&rrect(-94.0, -44.0, 188.0, 88.0, 34.0), 0xfdf8ec));
    }
    g.shape(&rrect(-270.0, -186.0, 540.0, 160.0, 30.0), if old { 0xa65a4a } else { 0x5f8fb8 });
    g.shape(&rrect(-270.0, -190.0, 540.0, 46.0, 20.0), 0xfdf8ec);
    for i in 0..4 {
        g.seg((-176.0 + i as f32 * 118.0, -130.0), (-190.0 + i as f32 * 126.0, -34.0), if old { 0x8a473a } else { 0x4d7aa1 }, 5.0);
    }
}

fn sofa(g: &Pen, old: bool) {
    let c = if old { 0x7d4a52 } else { 0x4f9a8f };
    legs(g, &[-220.0, 220.0], 30.0, 0x6b4a35);
    g.shape(&rrect(-246.0, -300.0, 492.0, 220.0, 46.0), c);
    g.seg((0.0, -290.0), (0.0, -160.0), dark(c, 0.22), 6.0);
    for m in [-1.0f32, 1.0] {
        g.shape(&rrect(if m < 0.0 { -236.0 } else { 4.0 }, -168.0, 232.0, 84.0, 24.0), light(c, 0.12));
    }
    g.shape(&rrect(-250.0, -100.0, 500.0, 76.0, 20.0), c);
    for m in [-1.0f32, 1.0] {
        g.shape(&rrect(m * 256.0 - 42.0, -216.0, 84.0, 192.0, 38.0), dark(c, 0.08));
    }
    g.at(-160.0, -204.0, -14.0, 1.0, 1.0, |g| g.shape(&rrect(-50.0, -46.0, 100.0, 92.0, 20.0), 0xf6c667));
}

fn bath(g: &Pen, old: bool) {
    // a curtain at one end and a duck on the edge
    for m in [-196.0, 196.0] {
        g.shape(&curve(&[(m - 26.0, -44.0), (m + 26.0, -44.0), (m + 34.0, 0.0), (m - 34.0, 0.0)], true), if old { 0xc98f3f } else { 0xb8c2c6 });
    }
    g.shape(&curve(&[(-272.0, -226.0), (0.0, -222.0), (272.0, -226.0), (250.0, -90.0), (196.0, -34.0), (0.0, -26.0), (-196.0, -34.0), (-250.0, -90.0)], true), 0xfaf6ec);
    g.shape(&rrect(-290.0, -244.0, 580.0, 34.0, 17.0), 0xfffdf6);
    g.limb(&curve(&[(236.0, -244.0), (236.0, -330.0), (206.0, -352.0), (178.0, -326.0)], false), if old { 0xc98f3f } else { 0xa7b0b5 }, 15.0);
    if old {
        return;
    }
    for (x, y, r) in [(-150.0, -258.0, 34.0), (-104.0, -266.0, 42.0), (-52.0, -256.0, 32.0), (-190.0, -250.0, 24.0)] {
        g.shape(&oval(x, y, r, r), 0xffffff);
    }
    g.shape(&oval(108.0, -268.0, 36.0, 25.0), 0xffc93c);
    g.shape(&oval(132.0, -302.0, 21.0, 21.0), 0xffc93c);
    g.fill(&oval(138.0, -306.0, 4.5, 4.5), INK);
    g.shape(&oval(155.0, -298.0, 12.0, 6.5), 0xf28c38);
}

fn desk(g: &Pen, old: bool) {
    legs(g, &[-236.0, 236.0], 190.0, 0x7a5238);
    g.shape(&rect(96.0, -178.0, 130.0, 150.0), WOOD);
    for y in [-162.0, -92.0] {
        g.line(&rect(108.0, y, 106.0, 56.0), dark(WOOD, 0.25), 5.0);
        g.fill(&oval(161.0, y + 28.0, 7.0, 7.0), 0xe0b04a);
    }
    if old {
        for i in 0..4 {
            g.at(-120.0, -210.0 - i as f32 * 17.0, (i as f32 * 2.3).sin() * 5.0, 1.0, 1.0, |g| g.shape(&rect(-70.0, -9.0, 140.0, 18.0), [RED, CREAM, TEAL, 0xc98f3f][i]));
        }
    } else {
        g.shape(&rect(-126.0, -232.0, 34.0, 36.0), 0x55565f);
        g.shape(&rrect(-232.0, -382.0, 246.0, 158.0, 12.0), 0x3a3b46);
        g.fill(&rrect(-218.0, -368.0, 218.0, 130.0, 6.0), 0x8fd0d6);
        for (i, w) in [120.0, 170.0, 90.0].iter().enumerate() {
            g.fill(&rect(-202.0, -350.0 + i as f32 * 32.0, *w, 13.0), 0xeaf7f6);
        }
    }
    g.shape(&rrect(-264.0, -204.0, 528.0, 26.0, 6.0), 0x8a5a3b);
    g.shape(&rrect(84.0, -256.0, 44.0, 52.0, 8.0), RED);
    g.line(&oval(134.0, -232.0, 14.0, 14.0), RED, 8.0);
}

fn poly_line(p: &[(f32, f32)]) -> skia_safe::Path {
    let mut b = skia_safe::PathBuilder::new();
    b.move_to(p[0]);
    for q in &p[1..] {
        b.line_to(*q);
    }
    b.detach()
}
