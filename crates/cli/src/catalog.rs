//! The page "Plug-ins": what there is, what it costs, what it needs, and whether it works.
use crate::hub::{Hub, KEYS_OF_D1, WRITERS, listener, variable};
use crate::plugins::{d1, files, writer};
use crate::settings::Config;
use crate::setup;
use anyhow::{Context, Result, bail, ensure};
use std::time::Instant;
use studio_domain::ports::{Choice, FactSource, Field, Painter, Part, PictureSource, Plug, Voice, Wanted};

impl Hub {
    /// The models of an online service. It is asked at most every ten minutes, and never
    /// without a key: nobody hears about the studio because a page was opened.
    fn offer(&self, s: &'static writer_server::Service) -> Vec<Choice> {
        let Some(key) = self.keys.get(s.id, s.variable) else { return s.choices(&[]) };
        let old = self.offers.lock().unwrap_or_else(|e| e.into_inner()).get(s.id).filter(|o| o.0.elapsed().as_secs() < 600).map(|o| o.1.clone());
        let has = old.unwrap_or_else(|| {
            let new = writer_server::Server::at(s, "", Some(key)).models();
            self.offers.lock().unwrap_or_else(|e| e.into_inner()).insert(s.id.into(), (Instant::now(), new.clone()));
            new
        });
        s.choices(&has)
    }

    /// The field for the key of a plug-in. The key itself never leaves this program.
    fn key(&self, id: &str, link: &str) -> Field {
        Field { id: "key".into(), name: "Key".into(), value: self.keys.about(id, variable(id)), secret: true, link: link.into(), ..Default::default() }
    }

    /// What can be chosen for the listener.
    pub fn ears(&self, c: &Config) -> Vec<Field> {
        let choice = |id: &str, title: &str, about: &str| Choice { id: id.into(), title: title.into(), about: about.into(), ..Default::default() };
        let models = vec![
            choice("models/whisper/ggml-large-v3-turbo-q5_0.bin", "Exact", "Hears Vietnamese and English well. About 2 seconds for a sentence on a Mac."),
            choice("models/whisper/ggml-small.bin", "Quick", "Five times faster, but in Vietnamese it mishears about every tenth word by itself."),
        ];
        let takes = vec![
            choice("1", "No", "Every sentence is taken as it comes."),
            choice("2", "Once more", "The clearer one of two is kept."),
            choice("3", "Up to 3 times", "The clearest one is kept. A sentence that is clear at once is said only once."),
            choice("5", "Up to 5 times", "For the clearest voice; a video of a minute may need a minute longer."),
        ];
        vec![
            Field { id: "model".into(), name: "Model".into(), value: c.whisper.model.clone(), options: models, ..Default::default() },
            Field { id: "takes".into(), name: "Say an unclear Vietnamese sentence again".into(), value: c.whisper.takes.clone(), options: takes, ..Default::default() },
        ]
    }

    fn plug(&self, id: &str, c: &Config) -> Plug {
        let model = |value: &str, options| Field { id: "model".into(), name: "Model".into(), value: value.into(), options, ..Default::default() };
        let mut p = Plug { id: id.into(), cost: "free".into(), ..Default::default() };
        let mut say = |name: &str, about: &str| (p.name, p.about) = (name.into(), about.into());
        match id {
            "ollama" => {
                say("Ollama", "A model on this computer. Nothing leaves it, and it works without the internet.");
                p.fields = vec![model(&c.ollama.model, writer_ollama::models())];
                (p.problem, p.fetch) = writer_ollama::problem(&c.ollama.model);
            }
            "claude" => {
                say("Claude", "Uses the Claude Code program you are logged in to. Much faster than a model on this computer; the idea, the articles and the story are sent to Anthropic.");
                (p.online, p.cost) = (true, "uses your Claude plan".into());
                p.fields = vec![model(&c.claude.model, writer_claude::Claude::models())];
                p.problem = writer_claude::Claude::problem();
            }
            "server" => {
                say("Another program", "LM Studio, llama.cpp, MLX or any service with the same language. It may need a key.");
                p.online = !["127.0.0.1", "localhost", "[::1]"].iter().any(|h| c.server.url.contains(&format!("//{h}")));
                p.cost = if p.online { "what the service asks".into() } else { "free".into() };
                let list = writer_server::Server::new(&c.server.url, "", self.keys.get(id, variable(id))).models();
                if list.is_empty() {
                    p.problem = format!("Nothing answers at {}.", c.server.url);
                } else if !list.iter().any(|m| m.id == c.server.model) {
                    p.problem = "Choose a model.".into();
                }
                p.fields = vec![Field { id: "url".into(), name: "Address".into(), value: c.server.url.clone(), ..Default::default() }, model(&c.server.model, list), self.key(id, "")];
            }
            "same" => {
                say("The same as the writer", "Whoever writes the story also translates it.");
                let w = self.plug(&c.plugins.writer, c);
                (p.online, p.cost, p.problem) = (w.online, w.cost, w.problem);
            }
            "whisper" => {
                say("Whisper", "Listens to the voice on this computer, in English and in Vietnamese. It makes mistakes too: a bad result means \"listen yourself\", not \"wrong\".");
                p.fields = self.ears(c);
                if !c.whisper.at(&self.root).ready() {
                    p.problem = "The model is not here yet.".into();
                    p.fetch = setup::size(&self.root, listener(c)).map(|gb| format!("Download, {gb:.1} GB")).unwrap_or_default();
                }
            }
            "wikipedia" => {
                say("Wikipedia", "Free articles with sources.");
                p.online = true;
            }
            "books" => {
                say("Wikipedia and old books", "Also looks for old books and newspapers on Wikisource. There is one for only a few topics, but it knows details that other videos do not tell.");
                p.online = true;
            }
            "review" => {
                say("Wikipedia and The Public Domain Review", "Adds 1,600 forgotten true stories that people have collected since 2011, and proposes them as ideas. Free, also to earn money; the author is named in the sources.");
                p.online = true;
            }
            "all" => {
                say("Wikipedia, The Public Domain Review and old books", "All sources together. It takes a little longer.");
                p.online = true;
            }
            "commons" => {
                say("Wikimedia Commons", "Photos and paintings that everybody may use, also to earn money.");
                p.online = true;
            }
            "sdcpp" => {
                say("FLUX.2 klein, on this computer", "Paints with stable-diffusion.cpp. One picture takes about a minute, and a video of a minute needs about 25. Free, also to earn money.");
                if !painter_sdcpp::Sdcpp::missing(&self.root.join(&c.sdcpp.dir)).is_empty() {
                    p.problem = "The program and its models are not here yet.".into();
                    p.fetch = setup::size(&self.root, setup::PAINTER).map(|gb| format!("Download, {gb:.1} GB")).unwrap_or_default();
                    if p.fetch.is_empty() {
                        p.problem = "There is no such program for this kind of computer yet; it needs a Mac with an Apple chip.".into();
                    }
                } else if !painter_sdcpp::Sdcpp::missing_moves(&self.root.join(&c.sdcpp.dir)).is_empty() {
                    p.more = "For the style \"TV anime\", in which people really move, it needs one thing more. The other painted styles work without it.".into();
                    p.fetch = setup::size(&self.root, setup::MOVES).map(|gb| format!("Download, {gb:.1} GB")).unwrap_or_default();
                }
            }
            "kokoro" => say("Kokoro", "11 voices on this computer."),
            "vieneu" => {
                say("VieNeu, on this computer", "25 voices from the North, the Centre and the South of Vietnam, for videos in Vietnamese (\"My pictures\"). They say English words right too. Free, also to earn money. It needs about 1.4 GB of memory while it speaks.");
                if !voice_vieneu::Vieneu::new(&self.root.join(&c.vieneu.dir), 1).ready() {
                    p.problem = "The voices are not here yet.".into();
                    p.fetch = setup::size(&self.root, setup::VIETNAMESE).map(|gb| format!("Download, {gb:.1} GB")).unwrap_or_default();
                }
            }
            "ffmpeg" => say("FFmpeg", "Makes the video files on this computer."),
            "folder" => say("A folder", &format!("Films are in the folder \"output\", real pictures in \"pictures\"{}. Copy them to keep them safe.", if c.folder.dir == "." { " of the studio".into() } else { format!(" of {}", c.folder.dir) })),
            "sqlite" => say("SQLite", "A file on this computer, to try something out (./run.sh try). Nobody else sees what is in it."),
            "d1" => {
                say("Cloudflare D1", "One database for the whole team. Each computer keeps a copy, so the pages are fast and can be read without the internet; what you change is sent to your account at Cloudflare. Films and pictures stay on the computer that made them.");
                (p.online, p.cost) = (true, "free for a team of normal size".into());
                p.fields = vec![self.key(id, KEYS_OF_D1)];
                if p.fields[0].value.is_empty() {
                    p.problem = "It needs your key.".into();
                }
            }
            _ => match writer_server::service(id) {
                Some(s) => {
                    say(s.name, s.about);
                    (p.online, p.cost) = (true, s.cost.into());
                    let mine = c.clone().online(id).map(|o| o.model.clone()).filter(|m| !m.is_empty()).unwrap_or(s.models[0].0.into());
                    p.fields = vec![self.key(id, s.keys), model(&mine, self.offer(s))];
                    if p.fields[0].value.is_empty() {
                        p.problem = "It needs your key.".into();
                    }
                }
                None => say("Nobody", "This part is switched off."),
            },
        }
        p.fetching = self.fetching.lock().unwrap_or_else(|e| e.into_inner()).get(id).cloned().unwrap_or_default();
        p
    }

    /// Every part of the studio with the plug-ins that can do it.
    pub fn list(&self) -> Vec<Part> {
        let c = self.config().clone();
        let part = |id: &str, name: &str, about: &str, chosen: &str, optional: bool, plugs: &[&str]| Part {
            id: id.into(),
            name: name.into(),
            about: about.into(),
            chosen: chosen.into(),
            optional,
            plugs: plugs.iter().map(|p| self.plug(p, &c)).collect(),
        };
        let p = &c.plugins;
        vec![
            part("writer", "Writer", "Finds ideas, writes the stories, checks them and proposes the pictures.", &p.writer, true, &WRITERS),
            part("standin", "Stand-in writer", "Goes on when the writer cannot answer: its free limit is used up, or the internet is gone.", &p.standin, true, &WRITERS),
            part("translator", "Translator", "Writes the subtitles in other languages.", &p.translator, true, &[&["same"], &WRITERS[..]].concat()),
            part("facts", "Facts", "Where stories are looked up.", &p.facts, true, &["wikipedia", "review", "books", "all"]),
            part("pictures", "Real pictures", "Where photos and paintings come from.", &p.pictures, true, &["commons"]),
            part("painter", "Painter", "Paints the pictures for the painted styles, where every picture is made for the story.", &p.painter, true, &["sdcpp"]),
            part("listener", "Listener", "Hears whether the voice can be understood: every Vietnamese sentence when it is spoken, and the finished video.", &p.listener, true, &["whisper"]),
            part("voice", "Voice", "Speaks the story.", &p.voice, false, &["kokoro"]),
            part("vietnamese", "Vietnamese voice", "Speaks the videos that are in Vietnamese.", "vieneu", false, &["vieneu"]),
            part("encoder", "Video files", "Makes the files for YouTube, TikTok and Reels.", &p.encoder, false, &["ffmpeg"]),
            part("ledger", "Database", "Keeps everything that you and your team make: channels, topics, stories, subtitles, posts and numbers.", &p.ledger, false, &[&p.ledger]),
            part("files", "Films and pictures", "Where finished films and real pictures are kept.", &p.files, false, &["folder"]),
        ]
    }

    /// Lets a plug-in do a little work, and says in words how it went.
    pub fn trial(&self, part: &str, plug: &str) -> Result<String> {
        let c = self.config().clone();
        let start = Instant::now();
        let secs = |s: Instant| format!("{:.1} seconds", s.elapsed().as_secs_f32());
        Ok(match (part, plug) {
            ("writer" | "standin" | "translator", p) => {
                let id = if p == "same" { &c.plugins.writer } else { p };
                let w = writer(&c, &self.keys, id)?.context("Nobody does this part.")?;
                let first = std::cell::Cell::new(None);
                let t = w.write_live("You are a dry, clever storyteller.", "Tell the story of the war that Australia lost to emus in 1932, in 60 to 80 words.", &|t| {
                    // a note in brackets says that the service lets us wait
                    if first.get().is_none() && !t.is_empty() && !t.starts_with('(') {
                        first.set(Some(start.elapsed().as_secs_f32()));
                    }
                    true
                })?;
                let n = t.split_whitespace().count();
                ensure!(n > 5, "It answered, but with only {n} words.");
                let (first, all) = (first.get().unwrap_or_default(), start.elapsed().as_secs_f32());
                format!("It works: {n} words in {all:.1} seconds. The first one came after {first:.1}, then {:.0} words a second.", n as f32 / (all - first).max(0.1))
            }
            ("facts", "wikipedia") => {
                let t = source_wikipedia::Wikipedia.titles(&["Emu War".into()])?;
                ensure!(t.iter().any(Option::is_some), "Wikipedia answered, but without the article.");
                format!("It works: found an article in {}.", secs(start))
            }
            ("facts", "books") => {
                let old = source_wikisource::WithOldBooks(source_wikipedia::Wikipedia).search("Ida Lewis")?;
                ensure!(old.iter().any(|h| h.0.starts_with("Wikisource")), "Wikipedia answered, but the old books did not.");
                format!("It works: found an old book in {}.", secs(start))
            }
            ("facts", "review" | "all") => {
                let review = self.review(source_wikipedia::Wikipedia);
                let hits = review.search("Los Angeles Alligator Farm")?;
                let name = hits.iter().find(|h| h.0.contains("Public Domain Review")).context("Wikipedia answered, but The Public Domain Review did not.")?;
                review.page(&name.0)?.context("The Public Domain Review answered, but without the story.")?;
                format!("It works: found a story about an alligator farm in {}.", secs(start))
            }
            ("pictures", "commons") => format!("It works: {} free pictures of the Eiffel Tower in {}.", pictures_commons::Commons.find("Eiffel Tower")?.len(), secs(start)),
            ("painter", "sdcpp") => {
                let p = painter_sdcpp::Sdcpp::new(&self.root.join(&c.sdcpp.dir), &self.root.join(".cache/work"));
                let r = p.paint(&Wanted { words: "Japanese anime film still, crisp ink lines, two-tone cel shading: a small wooden boat on a quiet blue sea".into(), width: 512, height: 512, seed: 1, ..Default::default() }, &|| true)?;
                ensure!(r.picture.len() > 20_000, "It painted, but the picture is empty.");
                format!("It works: painted a small picture in {}.", secs(start))
            }
            ("listener", "whisper") => {
                ensure!(c.whisper.at(&self.root).ready(), "The model is not here yet.");
                "The model is there.".into()
            }
            ("ledger", "sqlite") => "It works: the studio opened its file when it started.".into(),
            ("ledger", "d1") => {
                let (_, n) = ledger_d1::D1::new(d1(&c, &self.keys))?.holds()?;
                format!("It works: {n} videos are there. Cloudflare answered in {}.", secs(start))
            }
            ("files", _) => {
                let (files, name) = (files(&self.root, &c)?, "output/.test/hello.txt");
                files.write(name, b"hello")?;
                let same = files.read(name)?.is_some_and(|b| b == b"hello");
                files.remove("output/.test")?;
                ensure!(same, "It kept a file, but gave back another one.");
                format!("It works: kept a file, read it and removed it in {}.", secs(start))
            }
            ("voice", "kokoro") => "The voices are loaded.".into(),
            ("vietnamese", "vieneu") => {
                let v = voice_vieneu::Vieneu::new(&self.root.join(&c.vieneu.dir), c.vieneu.threads);
                let s = v.speak("Xin chào, mình là giọng nói của phim.", "vi_truc_ly", 1.0)?;
                format!("It works: spoke {:.1} seconds in {}.", s.samples.len() as f32 / s.sample_rate as f32, secs(start))
            }
            ("encoder", "ffmpeg") => {
                let o = std::process::Command::new("ffmpeg").arg("-version").output().context("FFmpeg is not installed (README, \"Set up\")")?;
                String::from_utf8_lossy(&o.stdout).split(" Copyright").next().unwrap_or("It works.").to_string()
            }
            _ => bail!("there is nothing to test"),
        })
    }
}
