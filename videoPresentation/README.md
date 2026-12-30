# risorgimento, the film

A presentation of the game in 90 seconds: what it is, what you can do in it, and one question at the end. **Can you unify Italy?**

Everything lives in this folder. The film uses the map, the models and the fonts of the game and films a separate copy of `risorgimento.exe`, so nothing outside this folder changes and your saves stay as they are.

## Make the video

You need Node 22 or newer and Chrome or Edge. There is nothing to install.

```
node make.mjs
```

The video appears in `output/`, 2560 by 1440 at 60 pictures a second. The first run films the game and takes up to ten minutes. Later runs only draw the film, in about two. When `risorgimento.exe` has changed, the next run films it again by itself, so the film always shows the game that is in the folder.

| Option | What it does |
| --- | --- |
| `--lang it` | Uses the words of `texts/it.json` |
| `--size 1080` | Makes a lighter file. `1440` is the usual size, `2160` the largest, and `720` stays below 20 MB for a message |
| `--stills` | Saves one picture of every scene to `output/stills-en/` instead of a video |
| `--keep` | Uses the pictures that are already filmed, although the game has changed |
| `--fresh` | Films the game again in any case |
| `--workers 2` | Uses fewer browsers at once, for a smaller computer |

If Chrome is in an unusual place, set `CHROME` to its path.

## Add a language

1. Copy `texts/en.json` to a new file, such as `texts/it.json`.
2. Translate the words between the quotes. Keep the names on the left as they are.
3. Set `language` to the name of the language and `locale` to its code, such as `it-IT`. The code decides how numbers are written: 7,896 or 7.896.
4. Run `node make.mjs --lang it --stills` and look at the pictures.
5. Run `node make.mjs --lang it`.

Long sentences wrap or become smaller by themselves. The film has no voice, so the music fits every language. Names of regions come from the map of the game and stay Italian. The screens of the game that you see in the film are in English, as the game is.

For an alphabet that Cinzel and DM Sans do not have, name two fonts of your computer in the text file:

```json
"fonts": {"head": "\"Noto Serif\"", "body": "\"Noto Sans\""}
```

`site` is empty. Write the address of the game there and it appears on the last picture.

## Change the film

| File | What is in it |
| --- | --- |
| `texts/en.json` | Every word on the screen |
| `film/cut.js` | The scenes and their lengths in bars of the music |
| `film/film.js` | What each scene shows |
| `film/world.js` | The map of the game under a free camera |
| `film/type.js`, `film/sparks.js` | Titles, captions, changes of scene and fireworks |
| `tools/takes.mjs` | What is filmed in the running game: camera, pointer and clicks |
| `tools/campaign.mjs` | The campaign that is on the screen while filming |
| `music/score.js`, `music/synth.js` | The music and the sounds, and the instruments that play them |
| `tools/render.mjs`, `tools/mp4.mjs` | Drawing the pictures and writing the video file |
| `tools/check.mjs` | Compares a finished video with the film |

The film presses the same buttons as a player. When a screen of the game changes, a take can stop with a message such as `economy: nothing to press at …`. Change that step in `tools/takes.mjs` and look at a few pictures of the take, which takes seconds: `node tools/record.mjs --takes economy --only 10,130,250` saves them in `work/stills/`.

The music follows the cut. If you make a scene longer in `film/cut.js`, change its section in `music/score.js` too. `work/` holds the filmed pictures and can be deleted at any time.

## Rights

The music and all sounds are calculated by `music/score.js`. They contain no recordings and no melodies of others, so the video can be published anywhere. Cinzel and DM Sans are free under the SIL Open Font License, as in the game.
