# oxivrm-lipsync

Give it sound, get mouth movement. It hears speech and tells how the mouth of a VRM avatar should look, live from a
microphone or a voice service, or for a finished recording.

- **Any language.** It listens to sounds, not words, and needs no text.
- **Offline and small.** A model of 36 KB is built in. No dependencies, no downloads.
- **Fast.** A second of speech takes about 3 ms of one processor core at 16 kHz mono, and 6 ms at 48 kHz stereo.

```rust
let mouth = &mut avatar.expressions.mouth;
// The shapes are smooth already. The mouth's normal, slower settings would skip most of p, b and m.
(mouth.opening, mouth.closing, mouth.ahead) = (0.015, 0.015, 0.015);

// A finished recording:
let track = oxivrm_lipsync::analyze(&samples, sample_rate, channels);
// Every frame, with how far the sound has played:
mouth.speak(track.shape_at(position + mouth.ahead));
```

```rust
// Sound that arrives bit by bit:
let mut lipsync = LipSync::new(sample_rate, channels);
lipsync.push(&new_samples);
mouth.speak(lipsync.shape());                                     // a microphone
mouth.speak(lipsync.track().shape_at(position + mouth.ahead));    // speech that you play yourself
```

Ask your audio player for `position` instead of counting time yourself, so that mouth and voice stay together. The
shapes are plain weights for aa, ih, ou, ee and oh, so the crate works without oxivrm too.

Try it on a recording, in a copy of the repository:
`cargo run --release -p oxivrm-lipsync --example mouth_shapes -- voice.wav`

## How well it hears

Measured on 150 recordings per language that the model was not trained on, compared with where a speech aligner puts
each sound. It was trained on English and Japanese only, so Spanish shows how it does in a new language.

| | Right vowel | Shut for p, b, m | Open in vowels | Closed in pauses |
|---|---|---|---|---|
| English | 63% | 91% | 95% | 90% |
| English, loud noise | 60% | 80% | 92% | 90% |
| English, loudness only | 27% | 59% | 90% | 92% |
| Japanese | 65% | 75% | 93% | 93% |
| Japanese, loud noise | 64% | 70% | 91% | 97% |
| Japanese, loudness only | 28% | 15% | 88% | 63% |
| Spanish | 57% | 77% | 87% | 88% |
| Spanish, loud noise | 53% | 69% | 86% | 87% |
| Spanish, loudness only | 31% | 45% | 86% | 90% |

"Right vowel" counts every hundredth of a second, choosing between five shapes, and most mistakes are between similar
ones. These are the shapes that the crate returns. After `Mouth` has smoothed them with the settings above, about a
tenth fewer of the p, b and m are fully shut.

"Loud noise" is hiss 10 dB below the voice. "Loudness only" opens the mouth as far as the sound is loud, which is what
apps without lip sync do.

## Good to know

- Live shapes come about 50 ms after the sound, because the model listens a little ahead before it decides. Speech that
  you receive before you play it has no delay.
- It expects one voice. Music and several people talking at once move the mouth too.
- Hand it the voice before you add effects, and without background music.

## Where the model comes from

It was trained from scratch by [tools/lipsync-training] on recordings from
[FLEURS](https://huggingface.co/datasets/google/fleurs) by Google (CC BY 4.0), timed with the
[Montreal Forced Aligner](https://montreal-forced-aligner.readthedocs.io) and its English and Japanese models
(CC BY 4.0). The recordings themselves are not part of this repository.

## License

Like all of oxivrm: [Apache 2.0](https://github.com/deanco-oy/oxivrm/blob/main/LICENSE-APACHE) or [MIT](https://github.com/deanco-oy/oxivrm/blob/main/LICENSE-MIT), at your option. Credit for the data behind the model is in the
[notices](https://github.com/deanco-oy/oxivrm/blob/main/crates/oxivrm-lipsync/THIRD-PARTY-NOTICES.md). Ship them with your program.

[tools/lipsync-training]: https://github.com/deanco-oy/oxivrm/blob/main/tools/lipsync-training/README.md
