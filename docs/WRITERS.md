# Writers compared

Measured on 2026-12-25 with `studio bench` on a MacBook with M5 (10 GPU cores) and 32 GB.
Every writer got the same facts and wrote a whole story of 65 to 120 seconds: draft,
corrections, second reading, scene ideas.

## Is the AI the reason why a video takes so long?

Yes, about two thirds of it. From an idea to both checked films with `gemma4:12b-nvfp4` on a
calm computer (2026-12-26), before and after the work was divided anew:

| Part | Dancing plague, before | after | Great Stink, before | after |
|---|---|---|---|---|
| Finding facts | 13 s | 14 s | 42 s | 40 s |
| Writing, checking, telling it better | 82 s | 79 s | 37 s | 58 s * |
| Choosing the pictures | 46 s | 36 s | 27 s | 19 s |
| Voice that was not ready yet | 1 s | 6 s | 1 s | 6 s |
| Drawing and saving, tall and wide | 75 s | 49 s | 61 s | 38 s |
| Listening to the result, measuring | 13 s | 3 s | 11 s | 3 s |
| **All** | **230 s** | **187 s** | **178 s** | **165 s** |

\* "before" found nothing to correct, "after" corrected 10 sentences: every story is another one,
so the writing part cannot be compared from two runs. The same finished script (89 seconds of
film, nothing recorded yet) can: 114 and 126 s before, 85 and 83 s after.

## Results

"Emu War" is also the example inside the writer's instructions, so models can copy from it.
"Dancing plague of 1518" is the fairer test.

| Writer | Emu War | Dancing plague | First letter | Letters a second | First draft invented | Left to look at |
|---|---|---|---|---|---|---|
| `claude:sonnet` | 39 s | **40 s** | 5-7 s | 250-290 | 0%, 3% | 0, 0 |
| `claude:haiku` | 78 s | 69 s | 7-14 s | 270-370 | 8%, 26% | 0, 1 |
| `ollama:qwen3.5:4b-nvfp4` | 232 s | 131 s | 5 s | 55-62 | 42%, 46% | 2, 2 |
| `ollama:gemma4:12b-nvfp4` | 361 s * | 264 s | 15-19 s | 29-37 | 32%, 58% | 0, 0 |
| `ollama:studio-writer` | 567 s * | 353 s | 18-21 s | 18-24 | 17%, 11% | 1, 4 |
| `ollama:gemma4:e4b-it-qat` | 174 s * | - | 5 s | 54 | 68% | 1 |
| `ollama:qwen3.5:9b-nvfp4` | 606 s | - | 11 s | 34 | 22% | 3 |

\* other programs were busy at the same time; the other runs were on a calmer machine.
"Invented" is what the second reading did not find in the articles, before correction. It is
judged by the same writer that wrote the text, so a careless reader may also look good.
Two stories are few: take the order seriously, not the last digit.

The table is older than the editor (`editor.rs`), who is asked once more when code finds
something that is not well told: about 10 seconds. `studio bench` now also counts these places,
in the first draft and at the end (column *craft*).

## Is it boring?

The points of the quality check measure the craft: volume, pace, words over a face. A dull story
can have 100 of 100. So the writer also plays a viewer who does not know the story
(`studio watch`). Measured on 2026-12-26 with `gemma4:12b-nvfp4`, about 15 seconds a story:

| Question | Result |
|---|---|
| Three dull sentences hidden in good stories: did they get the fewest points? | 14 of 14 stories |
| Would the viewer leave there? | 13 of 14 |
| The same story three times: are the same places dull? | mostly: 5 of 6 stories have a row that came back all three times; the sixth had none twice and one once |
| One number for the whole story: is it better than the article read aloud? | only 8 of 13, so there is no such number |

It finds the place, not the reason, and it is stricter than most people. Whether it agrees with
real viewers nobody knows yet: that needs published videos. In YouTube Studio the curve of a
video shows where people leave; compare it with the places found here. Test another writer with
`studio watch --prove <scripts>`.

**Old books** (`facts = "books"`): of 123 topics of our videos only two or three have a page in an
old book that is really about them. Old encyclopedias are left out: about science they are out of date.

## What to choose

- **Claude Sonnet** is about nine times faster than the local model, invents least, and its
  stories were the best to read. It needs Claude Code and a plan, uses that plan's limit, and
  sends the idea, the facts and the story to Anthropic. Haiku was slower here, because it
  thinks longer before it writes, and its stories were weaker.
- **studio-writer** (Gemma 4 12B) stays the best free and private one.
- **gemma4:12b-nvfp4** is the same model on Apple's own engine: about a quarter faster, but its
  first drafts invented more, and it repeats itself.
- The small models are quick and not good enough. Qwen 4B put an emu into a story about
  dancing; E4B was too short and two thirds of its first draft were not in the articles.
  Qwen 9B wrote so much while checking that it was the slowest of all.

Change it under **Settings**, **Plug-ins**, or in `studio.toml`.

## With a free key: Gemini

Measured on 2026-12-26 with a free key. `studio bench`, "Dancing plague of 1518", the whole
story with all checks; one run each, so take the order seriously and not the last digit:

| Model | Free calls a day | Whole story | First draft invented | Left to look at |
|---|---|---|---|---|
| `gemini-3.5-flash-lite` | 500 | **19 s** | 0% | 0 |
| `gemini-3.6-flash` | 20 | 27 s | 4% | 0, and the best to read |
| `gemini-3.1-flash-lite` | 500 | 121 s (it was busy) | 26% | 4 |

3.8 Flash did not answer within two minutes, Gemma 4 was overloaded, the bigger ones need 30 to
60 seconds for one answer. Models that make pictures, music or video are not free.

**`model = "auto"`** (the normal setting for Gemini) uses both: 3.6 Flash writes the story, Flash-Lite
does the many small checks. A model that is at its limit or silent is left out for a while and
the next one goes on. If all of them fail, the **stand-in** writer does (`standin = "ollama"`).

From the idea to both checked films, 62 to 72 seconds long:

| | Local `gemma4:12b` | Gemini, auto |
|---|---|---|
| Dancing plague | 187 s | 111 s (the story was written twice) |
| Great Stink | 165 s | 74 s |
| Rocket mail | - | 73 s |
| Bugs and Beasts Before the Law | - | 83 s |

With Flash-Lite alone the Dancing plague took 63 s, but the text of 3.6 Flash read better.

Google may use what is sent with a free key, and people may read it: nothing private belongs
into an idea.

Groq and OpenRouter are built in as well, and still not measured, because that needs a key:

```sh
studio bench "Dancing plague of 1518" --with groq:openai/gpt-oss-120b
```

Their free plans allow (their own pages, 2026-12-25): Groq 10 questions a minute, 100 a day and
200,000 tokens a day; OpenRouter 20 a minute and 50 a day. A video needs about 4 to 9 questions.

## Translating

The same video of 87 seconds, 38 lines. By reading, not by a number:

| Translator | Time for a language | How it reads |
|---|---|---|
| `claude:sonnet` | 14-16 s | natural, the jokes survive (Spanish, Hindi, Japanese, Vietnamese) |
| `ollama:studio-writer` | 100-130 s | easy to understand, with small mistakes in grammar (German, Indonesian) |

Nobody who speaks these languages as a first language has read them yet.

## Why the local one is slow

- It writes 6 to 7 tokens a second. Heat, power saving and other programs on the GPU were
  checked and are not the reason; the real reason is not known yet.
- A busy computer makes it worse: the 567 seconds were measured while other programs were
  busy, the 353 seconds were not. Memory was nearly full both times, with 10 to 13 GB
  moved to the disk. Closing a virtual machine or other big
  programs before a long video helps.
- Before each answer it reads 2,500 to 3,400 tokens, which takes 15 to 40 seconds. The second
  reading started with other words than the draft, so nothing could be reused. Since then all
  questions begin with the same facts, and only the wrong sentences are written again. By
  calculation that saves about a minute of six; it is not measured yet.
- Bigger models (Gemma 4 26B, Qwen 35B) need 16 GB and more and do not fit beside other programs.

## Measure again

```sh
studio bench "Dancing plague of 1518" --with ollama:studio-writer --with claude:sonnet
studio profile channels/weird-history/videos/emu-war.vs
```

The stories and all numbers are saved in `output/bench/`. Read the stories: the table cannot
tell whether a joke works.
