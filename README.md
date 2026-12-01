# wallace-thrasher

<a href="https://stretchie.net" target="_blank" rel="noopener noreferrer"><img src="https://img.shields.io/website?url=https%3A%2F%2Fstretchie.net&up_message=online&down_message=offline&label=site" alt="Website"></a>
<a href="https://github.com/willjasen/wallace-thrasher/blob/main/gpl-3.0.txt" target="_blank" rel="noopener noreferrer"><img src="https://img.shields.io/badge/source-GPLv3-blue" alt="Source license"></a>
<a href="https://creativecommons.org/licenses/by-sa/3.0/" target="_blank" rel="noopener noreferrer"><img src="https://img.shields.io/badge/data-CC--BY--SA%203.0-blue" alt="Data license"></a>
<a href="https://github.com/willjasen/wallace-thrasher/issues" target="_blank" rel="noopener noreferrer"><img src="https://img.shields.io/github/issues/willjasen/wallace-thrasher" alt="Open issues"></a>

a website project involving the works of [longmont potion castle](https://en.wikipedia.org/wiki/Longmont_Potion_Castle)

*you can call me stretchie*

### 🧭 Overview 🧭

this website allows for searching through data like subtitles within the longmont potion castle discography.

for help on how to use the web app, refer to the [instructions](https://stretchie.net/instructions) page.

this website can currently be viewed at:

- primary domain --> [stretchie.net](https://stretchie.net)

### 🎮 Features 🎮

there are four main features of various interests implemented:

- its basic feature is that albums and tracks have pages with the track pages containing the subtitles for the track
- its smart feature is that all of this aforementioned data is indexed so that search becomes possible
- its neat feature is that the lpc usb collection can be uploaded into the site and then tracks can be easily played, as well as one can jump into a track at the point of when a certain subtitle line is spoken.
- its thoughtful feature is that the website runs locally within the browser (there is no remote backend database that executes the searches)

### 📘 Backstory 📘

some time ago, i wanted to know one question - how many calls does [alex trebek](https://stretchie.net/alex-trebek/) show up in throughout the discography of lpc?

there are great resources like [talkin' whipapedia](https://talkinwhipapedia.fandom.com/) out there that have detailed info about albums, tracks, their subtitles, and other info, however its data isn't structured in a formal way and therefore is not indexedable in a way that can answer my original question. given that i've been programming since i was in elementary school, i knew i could create something that would tell me, and i wanted it to be something that i could share within the niche community of lpc.

### 🫡 A Pledge 🫡

when i began the venture of creating this magnificent package, i pledged that i would not monetize the website, and i still have no intentions of doing so. i created this as an effort of love for the works involved here and as a challenge to myself. it is the best homage that i can contribute to this little weird corner of the universe.

### 🤖 Disclosure 🤖

this project uses both local and cloud-based ai tools.

[whisper-webui](https://github.com/jhj0517/Whisper-WebUI) runs locally to transcribe LPC audio tracks and provide speaker diarization. additionally, running the ai model locally avoids sharing the LPC audio tracks with third-parties.

cloud ai tools like ChatGPT Work have been used to code, review, and improve the code of stretchie.

furthermore, it has been my stance that ai is both good and bad - i believe that these tools can be used in good, productive ways while acknowledging problems like ai slop and misinformation.

### ✍️ How to Contribute ✍️

GitHub users can contribute corrections directly from the website. Sign in with GitHub, use the **Suggest edits** option on a track, and submit your changes; the website will create a pull request for review.

### 📋 Attribution 📋

GitHub users that have contributed to the project can be viewed via the [Leaderboard](https://stretchie.net/suggestions).

the transcript and subtitle data on this website are merged with data from [Talkin' Whipapedia](https://talkinwhipapedia.fandom.com/) and its contributors. that data is used and distributed here under the [Creative Commons Attribution-ShareAlike 3.0 Unported (CC-BY-SA 3.0)](https://creativecommons.org/licenses/by-sa/3.0/) license, consistent with the wiki's own licensing.

### 🪪 Licensing & Rights 🪪

this project is **dual-licensed** — the source code and the JSON data are covered by separate licenses.

##### source code — GPLv3

GitHub users that have contributed to the project can be viewed via the [Leaderboard](https://stretchie.net/suggestions/)

all source code (Ruby plugins, Python scripts, JavaScript, HTML templates, YAML config, etc.) is licensed under the [GPLv3](https://github.com/willjasen/wallace-thrasher/blob/main/gpl-3.0.txt), and this license applies to all past versions and branches of the project. to help best illustrate this licensing, here's a list of what it entails:

1. anyone may copy, modify, and distribute this software *(throw it up and down)*
2. all distributions of this software must include the license and copyright notice always *(otherwise you're gettin' a citation)*
3. anyone may use this software privately *(even during a real hypnotic massage)*
4. anyone may use this software for commercial purposes *(cave of the winds might find it useful)*
6. if changes are made to the code, those changes must be indicated *(it better be real legible real quick)*
7. any and all modifications of this code base must without question be distributed with the same license, GPLv3 *(don't make me kick my boots around)*
8. this software is provided without warranty *(just like when those hubcaps came clean off the car)*
9. while it seems far out how such a case could arise, the software author or license can not be held liable for any damages inflicted by the software *(or your lips will be inflicted with the sidewalk)*

##### json data — CC-BY-SA 3.0

the JSON transcript and subtitle data files in `/assets/json/` are merged with data from [Talkin' Whipapedia](https://talkinwhipapedia.fandom.com/) and distributed here under the [Creative Commons Attribution-ShareAlike 3.0 Unported (CC-BY-SA 3.0)](https://creativecommons.org/licenses/by-sa/3.0/) license, per the wiki's share-alike requirement.

##### longmont potion castle retains all rights to his associated and respective works

if you enjoy the catalogue, please support the artist by purchasing merch from [the official website at noisetent.com](http://noisetent.com/lpcmerchandise.htm)

### 🤓 Technical Details 🤓

the [technical details](https://stretchie.net/technical-details) page contains the project's implementation details and status badges.

notes on version history can be found on the [version history](https://stretchie.net/version-history) page. browse the Talkin’ Whipapedia scrape, comparison, and merge archive on the [wiki data](https://stretchie.net/wiki-data/) page. browse the detailed transcription comparisons, review history, and approved Whisper changes on the combined [transcription and Whisper data](https://stretchie.net/transcription-data/) page.

the codename for this project was chosen as "wallace-thrasher", as it is an alias used in the original alex trebek call on lpc 7. from there, it was a natural decision to then call the web app "stretchie".

### 🏠 Run locally 🏠

Run `docker compose up -d website` to install the Ruby dependencies, build the site in production mode, and serve it locally. The first startup can take a while and requires network access. Run `docker compose logs -f website` to follow the build, then `docker compose port website 4000` to find its automatically assigned localhost port. Open that address in a browser. Recreate the service to rebuild after changing site files: `docker compose up -d --force-recreate website`. Stop it with `docker compose down`.

When running from a Git worktree, Git history may be inaccessible inside the container; sitemap dates then use source file modification times instead.

### 🧪 Testing 🧪

Install dependencies once with `npm install` and `(cd jekyll && bundle install)`. Run every test suite from the repository root with:

```sh
npm run test:all
```

This runs the top-level Node tests, all Python `unittest` tests, each Jekyll Ruby test in an isolated process, builds the production Jekyll site, and runs the Playwright tests in Docker. The build installs the pinned docfind CLI when needed. The full command requires Node.js and npm, Python 3, Ruby 3.1 or later with Bundler, Docker Compose, and network access to download docfind and the configured remote theme.

Run an individual suite with `npm test` (Node), `npm run test:python` (Python), or `npm run test:ruby` (Ruby). To run Playwright separately, run `npm run build:test-site` first, then `npm run test:e2e:docker`. The local `npm run test:e2e` command remains available when Playwright browsers are installed locally.

Alternatively, run the Node tests with `docker compose run --rm tests`. For browser tests, the website service's completed build can be used instead of `npm run build:test-site`.

The runbook in `runbooks/2026-12-01-wiki-rust-migration-assessment.md` documents the Rust migration evaluation and compatibility contract.

The Rust implementation is built with `cargo build --manifest-path rust/wiki-tool/Cargo.toml --release`. When built, `python/wiki_scrape_and_merge.py` automatically executes the Rust binary. Set `WIKI_TOOL_PYTHON=1` to use the Python fallback explicitly. Build and test the Rust tool with `cargo test --manifest-path rust/wiki-tool/Cargo.toml`.

### ☎️ Call Us! ☎️

if you'd like to speak further with the bangkok sod center, visit [stretchie.net](https://stretchie.net/about/?call=open) and use the **call** button in the bottom-left corner to call through your web browser. the microphone for this feature stays muted.

you can also call via regular phone to [+1 (445)-ASIASOD](tel:+1445ASIASOD).

<!-- TWILIO_CALL_STATS -->
