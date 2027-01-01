# Features

**strip-sequencer** turns the description of an animation and the time into the pixels of an addressable LED strip. This guide introduces its features one at a time, each building on the ones before it, and ends with [recipes](#recipes) for the common effects. Why the crate works this way is in [DESIGN.md](DESIGN.md), and complete programs are in the [examples](../examples/README.md).

Four types do the work, and each builds on the one before it:

| Type | What it is |
|------|------------|
| `Sequence` | The description of an animation: a list of steps, and whether it repeats. It holds no state, and usually sits in flash. |
| `Sequencer` | What plays a sequence. It keeps the playhead, the place on the sequence's timeline that shows now. |
| `Segment` | A run of pixels that shows a sequencer. A pixel delay lets each pixel lag the one before it, which is how an animation travels. |
| `Strip` | The list of segments. It draws them into an array of pixels you own, and says how long until the picture changes. |

## Table of Contents

**Describing an animation**

- [Setup](#setup)
- [Building a sequence](#building-a-sequence)
- [Start and landing colors](#start-and-landing-colors)
- [The rules of a sequence](#the-rules-of-a-sequence)
- [Colors](#colors)

**Showing it**

- [Playing a sequence](#playing-a-sequence)
- [The clock](#the-clock)
- [Sequences built at run time](#sequences-built-at-run-time)
- [Segments and the pixel delay](#segments-and-the-pixel-delay)
- [The list of segments](#the-list-of-segments)
- [Rendering and the hold](#rendering-and-the-hold)
- [Finishing](#finishing)
- [Brightness and gamma](#brightness-and-gamma)
- [Sending the pixels](#sending-the-pixels)
- [Drawing with a function](#drawing-with-a-function)

**[Recipes](#recipes)**

- Whole strip: [solid color](#solid-color), [fading to a new color](#fading-to-a-new-color), [blink](#blink), [breathe](#breathe)
- Moving: [comet](#comet), [rainbow](#rainbow), [wipe](#wipe), [twinkle](#twinkle)
- Showing a value: [static gradient](#static-gradient), [progress bar](#progress-bar), [meter](#meter)
- Several at once: [two animations side by side](#two-animations-side-by-side), [two halves converging](#two-halves-converging), [alert over a background](#alert-over-a-background)

**In an application**

- [Sharing between contexts](#sharing-between-contexts)
- [On Embassy](#on-embassy)
- [Logging with defmt](#logging-with-defmt)

## Setup

The examples in this guide share these declarations:

```rust
use strip_sequencer::*;

const PIXELS: usize = 30;

// The places of the sequencers in their array.
const MAIN: usize = 0;
const OTHER: usize = 1;

let mut pixels = [[0u8; 3]; PIXELS];                     // red, green and blue for each pixel
let mut seqs = [Sequencer::new(), Sequencer::new()];
let mut strip: Strip<PIXELS> = Strip::new();
```

They also call `millis()`, which stands for your platform's [clock](#the-clock).

**You own the pixels, the sequencers and the strip, and nothing in them refers to anything else.** A segment names its sequencer by its place in the array, so give each place a constant. The calls that draw are handed the array. None of the types has a lifetime, so all three can sit in one struct, in a `static` or in a task.

## Building a sequence

A sequence is a list of steps. `hold(color, ms)` jumps to a color and stays there, and `fade_to(color, ms, transition)` moves to one from wherever the step before it ended:

```rust
static TRAFFIC: SequenceBuf<3> = SequenceBuilder::new()
    .hold(Color::GREEN, 4000)
    .fade_to(Color::rgb8(255, 160, 0), 500, Transition::Linear)
    .hold(Color::RED, 4000)
    .build_const();
```

The light is green for four seconds, fades to amber in half a second, jumps to red for four seconds and starts over.

The number in `SequenceBuf<3>` is how many steps there is room for, and the builder takes it from there. A function that takes sequences of any size takes a `&Sequence`, or a `&'static Sequence` if it loads them. A `&SequenceBuf<N>` converts to it:

```rust
fn show(seq: &mut Sequencer, sequence: &'static Sequence) {
    seq.load(sequence);
    seq.play(millis());
}

show(&mut seqs[MAIN], &TRAFFIC);
```

Make a constant sequence a `static`, as here. `build_const()` then runs in the compiler, the sequence sits in flash, and one that breaks a [rule](#the-rules-of-a-sequence) does not compile. The error names the rule:

```text
error[E0080]: evaluation panicked: a fade must last at least 1 ms
```

### Transitions

The transition of a fade is the curve it follows:

| Transition | The fade |
|------------|----------|
| `Linear` | moves evenly |
| `EaseIn` | starts slowly and gets faster |
| `EaseOut` | starts fast and gets slower |
| `EaseInOut` | is slow at both ends |

### Steps that take no time

A `hold` may last 0 ms. It is never shown, but the next step fades from its color:

```rust
static FLASH: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RGB_WHITE, 0)                           // start from white...
    .fade_to(Color::BLACK, 1000, Transition::EaseOut)    // ...and fade out, every second
    .build_const();
```

### Repeating

A sequence is endless unless `repeat(n)` says how many times it plays:

```rust
static THREE_FLASHES: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RED, 120)
    .hold(Color::BLACK, 120)
    .repeat(3)
    .build_const();
```

An endless sequence is a ring: its first step fades from the color of its last.

## Start and landing colors

A finite sequence also has a color before it starts and one after it ends:

```rust
static POWER_ON: SequenceBuf<1> = SequenceBuilder::new()
    .start_color(Color::BLUE)
    .fade_to(Color::GREEN, 800, Transition::Linear)
    .landing_color(Color::GREEN)
    .repeat(1)
    .build_const();
```

| | What shows | If you leave it out |
|---|------------|---------------------|
| `start_color` | Before the start. The first step of the first pass also fades from it. | Black |
| `landing_color` | After the end, for as long as the sequence is loaded. | The color of the last step |

So `POWER_ON` fades from blue to green once, and stays green. It would do the same without the call to `landing_color()`.

When all pixels are in step, nobody sees the time before the start. It matters as soon as [pixels lag](#segments-and-the-pixel-delay), because the pixels an animation has not reached yet show the start color. That is how a [wipe](#wipe) works.

An endless sequence has neither end, and the builder refuses both colors.

## The rules of a sequence

| `SequenceError` | Rule |
|-----------------|------|
| `NoSteps` | There is at least one step. |
| `TooManySteps` | There are no more steps than the sequence has room for. |
| `ZeroDurationFade` | A fade takes some time. Only a `hold` may take none. |
| `ZeroRepeatCount` | `repeat()` takes at least 1. For an endless sequence, leave it out. |
| `StartColorOnEndless`, `LandingColorOnEndless` | An endless sequence has no start and no end. |
| `ZeroLengthLoop` | An endless sequence takes some time. |
| `TooLong` | A sequence lasts at most 2^29 ms, about 6.2 days, with all its repeats. An endless one may take that long for each loop. |

`build_const()` turns a broken rule into a compile error. `build()` returns it as an `Err`, for a sequence [built at run time](#sequences-built-at-run-time). Once a sequence is built, nothing that plays or draws it can fail.

## Colors

A `Color` has 16 bits for each of red, green, blue and white, so that a slow fade stays smooth. They are cut to 8 bits only on the way into the pixels. Every function that makes one is a `const fn`, so a palette costs no more than its flash:

```rust
const AMBER: Color = Color::rgb8(255, 160, 0);           // 0 to 255 for each channel
const DEEP: Color = Color::rgb(0, 0, 20000);             // 0 to 65535 for each channel
const TEAL: Color = Color::hsv(0x7000, 255, 200);        // hue, saturation, value
const BLEND: Color = Color::lerp(AMBER, DEEP, 32768);    // halfway from amber to deep
```

- The hue in `hsv()` runs once around the color wheel from 0 to 65535, so `wrapping_add()` on a `u16` turns it. Saturation and value run from 0 to 255.
- `lerp()` runs from the first color at 0 to the second at 65535.
- `Color::BLACK`, `RED`, `GREEN`, `BLUE` and `RGB_WHITE` are each at full level.
- `Color::rgb(255, 0, 0)` is too dim to see. For values from 0 to 255, use `rgb8()`.

### The white channel

Some strips, such as the SK6812 RGBW, have a white LED in every pixel. Draw into pixels of four bytes, `[[0u8; 4]; PIXELS]`, and set the white with `Color::rgbw(r, g, b, w)`. `Color::rgbw(0, 0, 0, 65535)` is the white LED alone, and fades blend white like the other channels.

The other functions leave white at 0, and `Color::RGB_WHITE` is white mixed from red, green and blue, so it works on every strip. To move the common part of a color over to the white LED, do it on the colors you build, since the right amount [depends on the strip](DESIGN.md#color).

Pixels of three bytes leave the white out, so what is set there does not show.

## Playing a sequence

A sequencer has a playhead, and four calls that control it:

```rust
seqs[MAIN].load(&TRAFFIC);      // the playhead is at 0, and stands still
seqs[MAIN].play(millis());      // it follows the clock from where it stands
seqs[MAIN].pause(millis());     // it stands still where it is
seqs[MAIN].seek(250);           // it moves to 250 ms, and stands still there
```

Any of them can be called at any time, and none can fail. Here is the playhead of a sequence through six calls:

```text
    clock   call           playhead
    1000    load(&S)       0
    1000    play(1000)     follows the clock: 300 at 1300
    1500    pause(1500)    500, and stays there
    4000    play(4000)     carries on: 700 at 4200
    5000    seek(2000)     2000, and stays there
    6000    play(6000)     carries on: 2100 at 6100
```

| To | Do |
|----|----|
| start from the top | `seek(0)`, then `play(now)` |
| stop, and show the first frame | `seek(0)` |
| go on after a pause | `play(now)` |
| start another sequence | `load(&OTHER_SEQUENCE)`, then `play(now)` |
| show nothing | assign a new sequencer: `seqs[MAIN] = Sequencer::new()` |

Calling `play()` while playing or `pause()` while paused changes nothing, so a repeated call never makes an animation jump.

**A sequencer you never play is an input.** `seek()` then sets what shows directly, and the strip has nothing to redraw until you call it again. The [progress bar](#progress-bar) and the [solid color](#solid-color) work this way.

Three calls read a sequencer back:

- `is_playing()` is whether the playhead follows the clock.
- `playhead(now)` is where it is. In an endless sequence that is the position within the loop, so after `seek(5000)` on a loop of 1000 ms it reads 0.
- `sample(now)` is the color at the playhead, before brightness and gamma, and how long it stays.

## The clock

The crate reads no clock. Every call that depends on the time takes `now`, a `u64` of milliseconds. Read the clock once per frame, and pass the same reading to every call:

| Platform | `now` |
|----------|-------|
| Embassy | `Instant::now().as_millis()` |
| SysTick | a `u64` counter that its interrupt increments once per millisecond |
| A 32-bit counter of milliseconds | extended to 64 bits, as below |

A 32-bit counter of milliseconds wraps after 49.7 days, and every animation would jump with it. Passing one does not compile, because `now` is a `u64`. **Do not cast it to make the error go away.** `u64::from(tick)` compiles, and the tick still wraps. Extend it instead:

```rust
/// Call `extend()` at least once every 49 days.
struct Clock64 {
    last: u32,
    total: u64,
}

impl Clock64 {
    fn extend(&mut self, tick: u32) -> u64 {
        self.total += u64::from(tick.wrapping_sub(self.last));    // right across the wrap too
        self.last = tick;
        self.total
    }
}
```

This needs a tick that uses all 32 bits before it wraps. A 32-bit microsecond counter divided by 1000 does not, and the time would jump by weeks every 71.6 minutes. Extend the microseconds instead, calling `extend()` at least once every 71 minutes, and divide what it returns by 1000.

## Sequences built at run time

`build()` checks the same [rules](#the-rules-of-a-sequence) as `build_const()`, and returns the first that is broken:

```rust
fn pulse(color: Color, ms: u32) -> Result<SequenceBuf<2>, SequenceError> {
    SequenceBuilder::new()
        .fade_to(color, ms, Transition::EaseInOut)
        .fade_to(Color::BLACK, ms, Transition::EaseInOut)
        .build()
}
```

`load()` only borrows a sequence, and needs one that is never changed or moved: a `static`. A sequencer can instead own the one it plays, if its type says how much room to keep:

```rust
const USER: usize = 0;

let mut seqs = [Sequencer::<SequenceBuf<2>>::with_storage()];

match pulse(Color::hsv(0x5555, 255, 255), 800) {
    Ok(sequence) => {
        seqs[USER].load_owned(sequence);
        seqs[USER].play(millis());
    }
    Err(error) => show_error(error),    // displayed as "a fade must last at least 1 ms"
}
```

- `load_owned()` does what `load()` does: the playhead goes to 0 and stands still.
- Such a sequencer can also `load(&TRAFFIC)`, of any size. The room is only for what it owns.
- The sequencers in an array have one type, so each of them gets the room.
- When the number of steps is only known at run time, make room for the most you accept. A `SequenceBuf<16>` holds any number up to 16.

To change a sequence without starting it over, such as while the user turns a color knob, put the playhead back where it was:

```rust
fn recolor(seq: &mut Sequencer<SequenceBuf<2>>, sequence: SequenceBuf<2>, now: u64) {
    let playhead = seq.playhead(now);
    seq.load_owned(sequence);
    seq.seek(playhead);
    seq.play(now);
}
```

## Segments and the pixel delay

A segment shows one sequencer on a run of pixels:

```rust
strip.add(Segment::new(0..PIXELS, MAIN).pixel_delay_ms(16)).unwrap();
```

Here each pixel is 16 ms behind the one before it. Pixel *i* of the segment looks *i* × 16 ms behind the playhead, so while the sequencer plays, it shows what pixel 0 showed that long ago. Different delays give very different effects:

| Pixel delay | Sequencer | What you see |
|-------------|-----------|--------------|
| 0, the default | playing | The whole segment in step: [blink](#blink), [breathe](#breathe) |
| Tens of ms | playing | A wave along the segment: [comet](#comet), [wipe](#wipe) |
| The loop divided by the number of pixels | playing | The whole loop at once, turning: [rainbow](#rainbow) |
| The same | not playing | The same, standing still: [static gradient](#static-gradient) |
| Negative | either | The mirror image of the same delay without the minus: a wave starts at the last pixel, and takes as long |

There are two ways to set it, and the last call counts:

- **`pixel_delay_ms(ms)` is a speed.** A comet at 16 ms per pixel moves equally fast on every strip, and takes longer on a longer one.
- **`spread_ms(total)` is a fit.** It divides a time between the pixels, so `spread_ms(3000)` shows a loop of 3000 ms exactly once, whatever the length of the segment. On a ring it joins up without a seam, because the share of each pixel is kept to a fraction of a millisecond.

A pixel can lag by up to 2.3 hours, and both calls clamp a delay that is longer.

Several segments can show one sequencer, on one strip or on several, and then run in step.

## The list of segments

`strip.add(segment)` puts a segment at the end of the strip's list. The list is the order of painting: **where segments overlap, the later one covers the earlier.** So a background goes in first, and anything over it after that.

- A strip has room for 4 segments. For another number, say so in its type: `Strip<PIXELS, 8>`.
- `add()` returns `Err(StripFull)` when there is no room. Where the segments are fixed when you write the code, `unwrap()` is right.
- A segment that runs past the end of the strip is cut off there.
- Pixels that no segment covers are black.

**The strip knows a segment by its sequencer.** `strip.remove(MAIN)` removes every segment that shows that sequencer, and does nothing if there are none. `strip.remove_all()` empties the list, and leaves the brightness as it is.

To move, resize or otherwise change a segment, remove it and add another:

```rust
strip.remove(MAIN);
strip.add(Segment::new(0..PIXELS / 2, MAIN)).unwrap();
```

The animation carries on where it was, because the playhead is in the sequencer. The new segment also goes on top of the list, so if there are overlays over it, remove them and add them again.

## Rendering and the hold

`render()` draws the picture for this moment into the pixels. It returns the **hold**, which is how long the picture stays as it is:

```rust
loop {
    let now = millis();
    let hold = strip.render(&mut pixels, &seqs, now);
    write_to_strip(&pixels);

    match hold {
        Hold::Changing => sleep_ms(16),            // about 60 frames a second
        Hold::For(ms) => sleep_ms_or_event(ms.get()),
        Hold::Forever => wait_for_event(),
    }
}
```

| Hold | Meaning | What to do |
|------|---------|------------|
| `Changing` | Something is fading. | Render again at your frame rate. |
| `For(ms)` | Nothing changes for that many milliseconds. It is never 0. | Sleep for as long. |
| `Forever` | Nothing changes until your code changes something. | Sleep until it does. |

The variants are ordered by urgency, so with several strips the time to sleep is the `min()` of their holds.

**After any other call, render again.** Calls such as `play()`, `add()` and `set_brightness()` change what the strip should show, but not the pixels, and the last hold did not take them into account. A loop that sleeps needs a way to be woken.

`render()` changes nothing but the pixels it is handed. Two buffers can therefore take turns, one being drawn while a DMA channel sends the other.

A late `render()` shows the right colors for the time it is called, so a busy device drops frames and never falls behind. The hold can be shorter than you expect, but never too long: it ends with the step, even if the next step has the same color.

A segment whose sequencer is not in the array is not drawn.

## Finishing

`strip.finished(MAIN, &seqs, now)` is true when the sequencer is playing a finite sequence and every pixel that shows it has landed. With a pixel delay that is later than the end of the sequence, because the last pixel lags. It is false for a sequencer that is paused, endless or not on the strip.

The strip never removes a finished segment by itself, because only you know whether it should go. A finished [wipe](#wipe) has to stay, since it is what keeps the strip lit, while an [alert](#alert-over-a-background) should make way for the background. Check each one that should go in the frame loop, and remove it there.

## Brightness and gamma

`strip.set_brightness(level)` dims the whole strip, from 0 to 255, which is the default. It is even to the eye: 128 looks about half as bright, and emits about a fifth of the light.

That is because the strip applies **gamma**, a curve that makes a fade look even all the way down, where the bare LED would seem to stay bright and then snap off. Write colors as they should look, and leave the curve to the strip.

The price is that dim colors go dark before the brightness reaches 0:

| Channel, of 255 | Black below a brightness of |
|----------------:|----------------------------:|
| 255 | 22 |
| 128 | 43 |
| 64 | 87 |

So a mixed color loses its weaker channels first, and shifts in hue as it dims. If a strip will run at a low brightness, choose colors whose channels are at 0 or near full.

## Sending the pixels

After `render()` each pixel holds red, green and blue, and white if it has four bytes. The chip often wants another order, such as green first for a WS2812, and that is up to the driver.

A driver that implements [`SmartLedsWrite`](https://docs.rs/smart-leds-trait) takes the pixels as they are:

```rust
leds.write(pixels.iter().copied()).unwrap();
```

One for an RGBW strip has a pixel type of its own, so convert on the way:

```rust
leds_rgbw.write(pixels_rgbw.iter().map(|&[r, g, b, w]| RGBW { r, g, b, a: White(w) })).unwrap();
```

Embassy has no driver for these strips on an STM32, but the examples have [one](../examples/nucleo-h753zi/src/ws2812.rs) that you can copy. It takes `&pixels` of three bytes or of four.

To write to a peripheral yourself, take the bytes in the order of the chip:

```rust
for [r, g, b] in pixels {
    send_bytes(&[g, r, b]);
}
```

## Drawing with a function

A segment can draw with a function of yours in place of the sequence. The function is asked for each pixel in each frame, and has this type:

```rust
type ColorFn = fn(playhead_ms: i32, index: u16, count: u16) -> Sample;
```

It gets the playhead of that pixel, with its lag already subtracted, the index of the pixel in the segment, and the number of pixels in the segment. It returns a `Sample`: the color, and its [hold](#rendering-and-the-hold). Here a random eighth of the pixels lights up, and changes every 128 ms:

```rust
fn sparkle(playhead_ms: i32, index: u16, _count: u16) -> Sample {
    let t = playhead_ms as u32;
    let lit = hash(hash(index.into()) ^ (t / 128)) % 8 == 0;
    Sample {
        color: if lit { Color::RGB_WHITE } else { Color::BLACK },
        hold: Hold::for_ms(128 - t % 128),
    }
}

seqs[MAIN] = Sequencer::new();
seqs[MAIN].play(millis());

strip.add(Segment::new(0..PIXELS, MAIN).color_fn(sparkle)).unwrap();
```

**A function that needs only the time needs no sequence.** With nothing loaded the playhead counts the milliseconds since `play()`, and starts over after 6.2 days.

**The hold is a promise.** The device sleeps on it, so a color that changes sooner than the function said is seen late. When in doubt, return `Hold::Changing`. `Hold::for_ms(ms)` makes a hold from a time that may be 0, which is `Changing`.

Return `Hold::Forever` only for a color that never changes again. Do not return it because your sequencer is standing still: the strip handles that by itself, and if you played the sequencer later, the strip would freeze. On a finite sequence, `Forever` from every pixel is also what makes the segment [finished](#finishing).

**The function keeps no state.** The same arguments give the same color. It is a plain `fn`, so a closure works only if it captures nothing. If it needs settings, keep them in a `static`, such as an `AtomicU16`. It can ask a sequence for a color, as in `TRAFFIC.at(playhead_ms)`, at whatever playhead it likes, and that is how [twinkle](#twinkle) gives every pixel a moment of its own.

These help inside one. None of them divides, which matters on a Cortex-M0, where every division is a library call:

| Function | Returns |
|----------|---------|
| `hash(x)` | A `u32` that looks random, and is always the same for the same `x`. `hash(index.into()) % span` scatters pixels evenly, and does not divide either if `span` is a constant power of two. |
| `lerp(a, b, t)` | A `u16` between two others, as `Color::lerp()` does for colors. |
| `transition.ease(t)` | `t` along the curve of a [transition](#transitions). |

`t` runs from 0 to 65535 in both.

## Recipes

Each recipe builds on the [setup](#setup). A sequence that it does not define, such as `COMET`, is in the recipe of that name. For a single LED, use [rgb-sequencer](https://github.com/HybridChild/rgb-sequencer).

### Solid color

```rust
static READY: SequenceBuf<1> = SequenceBuilder::new().hold(Color::BLUE, 1000).build_const();

seqs[MAIN].load(&READY);                                 // and never play it
strip.add(Segment::new(0..PIXELS, MAIN)).unwrap();
```

`render()` returns `Hold::Forever`, so the device sleeps until something changes. If the sequence were playing, the device would wake up every second to draw the same blue. How long the step lasts makes no difference here.

### Fading to a new color

For a status light that never jumps. Each call fades from the color that shows at that moment, also in the middle of the last fade:

```rust
fn show_status(seq: &mut Sequencer<SequenceBuf<1>>, color: Color, now: u64) {
    let fade = SequenceBuilder::new()
        .start_color(seq.sample(now).color)
        .fade_to(color, 300, Transition::Linear)
        .repeat(1)
        .build();
    if let Ok(fade) = fade {
        seq.load_owned(fade);
        seq.play(now);
    }
}

let mut seqs = [Sequencer::<SequenceBuf<1>>::with_storage()];

strip.add(Segment::new(0..PIXELS, MAIN)).unwrap();       // once
show_status(&mut seqs[MAIN], Color::GREEN, millis());    // for each new color
```

It works for a segment without a pixel delay, where one color shows at a time.

### Blink

```rust
static BLINK: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RED, 500)
    .hold(Color::BLACK, 500)
    .build_const();

seqs[MAIN].load(&BLINK);
seqs[MAIN].play(millis());
strip.add(Segment::new(0..PIXELS, MAIN)).unwrap();
```

### Breathe

```rust
static BREATHE: SequenceBuf<2> = SequenceBuilder::new()
    .fade_to(Color::RGB_WHITE, 1000, Transition::EaseInOut)
    .fade_to(Color::BLACK, 1000, Transition::EaseInOut)
    .build_const();

seqs[MAIN].load(&BREATHE);
seqs[MAIN].play(millis());
strip.add(Segment::new(0..PIXELS, MAIN)).unwrap();
```

### Comet

A bright head with a fading tail:

```rust
static COMET: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RGB_WHITE, 50)
    .fade_to(Color::BLACK, 450, Transition::Linear)
    .build_const();

seqs[MAIN].load(&COMET);
seqs[MAIN].play(millis());
strip.add(Segment::new(0..PIXELS, MAIN).pixel_delay_ms(16)).unwrap();
```

The head comes back every 500 ms. One pass over 30 pixels takes 30 × 16 = 480 ms, so there is nearly always one comet on the strip. With a longer loop there are pauses between them, and with a shorter one there are several at once.

### Rainbow

The whole color wheel, spread across the strip and turning:

```rust
static RAINBOW: SequenceBuf<6> = SequenceBuilder::new()
    .fade_to(Color::hsv(0x2AAA, 255, 255), 500, Transition::Linear)    // red to yellow
    .fade_to(Color::hsv(0x5555, 255, 255), 500, Transition::Linear)    // to green
    .fade_to(Color::hsv(0x8000, 255, 255), 500, Transition::Linear)    // to cyan
    .fade_to(Color::hsv(0xAAAA, 255, 255), 500, Transition::Linear)    // to blue
    .fade_to(Color::hsv(0xD555, 255, 255), 500, Transition::Linear)    // to magenta
    .fade_to(Color::hsv(0x0000, 255, 255), 500, Transition::Linear)    // and back to red
    .build_const();

seqs[MAIN].load(&RAINBOW);
seqs[MAIN].play(millis());
strip.add(Segment::new(0..PIXELS, MAIN).spread_ms(3000)).unwrap();
```

### Static gradient

The rainbow, never played:

```rust
seqs[MAIN].load(&RAINBOW);
strip.add(Segment::new(0..PIXELS, MAIN).spread_ms(3000)).unwrap();
```

`seqs[MAIN].seek(ms)` turns it to another position.

### Wipe

Green sweeps along a dark strip, and stays:

```rust
static WIPE: SequenceBuf<1> = SequenceBuilder::new()
    .start_color(Color::BLACK)
    .fade_to(Color::GREEN, 200, Transition::Linear)
    .landing_color(Color::GREEN)
    .repeat(1)
    .build_const();

seqs[MAIN].load(&WIPE);
seqs[MAIN].play(millis());
strip.add(Segment::new(0..PIXELS, MAIN).pixel_delay_ms(30)).unwrap();
```

The last pixel starts 29 × 30 = 870 ms after the first, so the wipe takes 1070 ms. The segment has to stay on the strip afterwards, because its landing color is what keeps the strip green. `pixel_delay_ms(-30)` wipes from the other end.

### Progress bar

A wipe that is moved by a value and not by the clock:

```rust
static PROGRESS: SequenceBuf<1> = SequenceBuilder::new()
    .start_color(Color::BLACK)
    .fade_to(Color::RED, 10, Transition::Linear)
    .landing_color(Color::RED)
    .repeat(1)
    .build_const();

// Call it whenever the value changes, and render.
fn set_progress(seq: &mut Sequencer, percent: u8) {
    seq.seek(i32::from(percent) * PIXELS as i32 * 10 / 100);
}

seqs[MAIN].load(&PROGRESS);                              // and never play it
strip.add(Segment::new(0..PIXELS, MAIN).pixel_delay_ms(10)).unwrap();
```

Every pixel has 10 ms of the timeline to itself. Those the playhead has passed show the landing color, and those it has not reached show the start color. The one it stands in is partly lit, so the end of the bar moves smoothly and not a pixel at a time.

### Meter

A progress bar that runs from green to red along its length. The color belongs to the place on the strip, which a step cannot know, so it takes a [function](#drawing-with-a-function):

```rust
fn meter(playhead_ms: i32, index: u16, count: u16) -> Sample {
    let last = u32::from(count.max(2) - 1);
    let place = u32::from(index) * 65535 / last;
    let full = Color::lerp(Color::GREEN, Color::RED, place as u16);
    let lit = playhead_ms.clamp(0, 10) * 65535 / 10;
    Sample {
        color: Color::lerp(Color::BLACK, full, lit as u16),
        hold: Hold::Changing,
    }
}

seqs[MAIN] = Sequencer::new();
strip.add(Segment::new(0..PIXELS, MAIN).pixel_delay_ms(10).color_fn(meter)).unwrap();
```

`set_progress()` from the [progress bar](#progress-bar) moves it. As there, a pixel that the bar has not reached has a playhead below 0, and one that it has passed has a playhead of 10 or more. The function needs no more than that, so no sequence is loaded.

### Twinkle

Every pixel flashes at a moment of its own:

```rust
static TWINKLE: SequenceBuf<2> = SequenceBuilder::new()
    .fade_to(Color::RGB_WHITE, 80, Transition::Linear)
    .fade_to(Color::BLACK, 1900, Transition::Linear)
    .build_const();

// Each pixel looks at its own place in the loop of 1980 ms.
fn scattered(playhead_ms: i32, index: u16, _count: u16) -> Sample {
    TWINKLE.at(playhead_ms - (hash(index.into()) % 1980) as i32)
}

seqs[MAIN].load(&TWINKLE);
seqs[MAIN].play(millis());
strip.add(Segment::new(0..PIXELS, MAIN).color_fn(scattered)).unwrap();
```

The strip repeats itself every 1980 ms.

### Two animations side by side

Two segments, each with a sequencer of its own:

```rust
let now = millis();
seqs[MAIN].load(&BLINK);
seqs[MAIN].play(now);
seqs[OTHER].load(&COMET);
seqs[OTHER].play(now);

strip.add(Segment::new(0..15, MAIN)).unwrap();
strip.add(Segment::new(15..30, OTHER)).unwrap();
```

### Two halves converging

Two segments on one sequencer with opposite delays, so each half is the mirror image of the other:

```rust
seqs[MAIN].load(&COMET);
seqs[MAIN].play(millis());

strip.add(Segment::new(0..15, MAIN).pixel_delay_ms(20)).unwrap();
strip.add(Segment::new(15..30, MAIN).pixel_delay_ms(-20)).unwrap();
```

### Alert over a background

Three red flashes over a slow blue breathe:

```rust
const BACKGROUND: usize = 0;
const ALERT: usize = 1;

static CALM: SequenceBuf<2> = SequenceBuilder::new()
    .fade_to(Color::BLUE, 1500, Transition::EaseInOut)
    .fade_to(Color::BLACK, 1500, Transition::EaseInOut)
    .build_const();

static ALARM: SequenceBuf<2> = SequenceBuilder::new()
    .hold(Color::RED, 120)
    .hold(Color::BLACK, 120)
    .repeat(3)
    .build_const();

fn raise_alert(seqs: &mut [Sequencer], strip: &mut Strip<PIXELS>, now: u64) {
    seqs[ALERT].load(&ALARM);
    seqs[ALERT].play(now);
    strip.remove(ALERT);                                 // the last one, if it is still showing
    strip.add(Segment::new(0..PIXELS, ALERT)).unwrap();  // on top of the background
}

seqs[BACKGROUND].load(&CALM);
seqs[BACKGROUND].play(millis());
strip.add(Segment::new(0..PIXELS, BACKGROUND)).unwrap();
```

And in the frame loop, before `render()`:

```rust
if strip.finished(ALERT, &seqs, now) {
    strip.remove(ALERT);
}
```

When the alert goes, the background is where it would have been without it. To cancel an alert early, call `strip.remove(ALERT)` yourself.

## Sharing between contexts

Within one context the borrow checker keeps a control call out of the middle of a frame. To make control calls from an interrupt or another task, put everything in one struct, behind whatever lock the platform has:

```rust
struct Leds {
    pixels: [[u8; 3]; PIXELS],
    seqs: [Sequencer; 2],
    strip: Strip<PIXELS>,
}

impl Leds {
    const fn new() -> Self {
        Self {
            pixels: [[0; 3]; PIXELS],
            seqs: [Sequencer::new(), Sequencer::new()],
            strip: Strip::new(),
        }
    }

    fn frame(&mut self, now: u64) -> Hold {
        self.strip.render(&mut self.pixels, &self.seqs, now)
    }
}
```

`Leds::new()` is a `const fn`, so the struct can be a `static` in a `critical_section::Mutex<RefCell<Leds>>`, or a shared resource in RTIC. After a control call from elsewhere, wake the frame loop.

The simplest arrangement has no lock at all: let one context own the strip, and send it events. The next section does that.

## On Embassy

One task owns everything, and sleeps until the picture changes or an event arrives on a channel:

```rust
loop {
    let now = Instant::now().as_millis();
    if strip.finished(ALERT, &seqs, now) {
        strip.remove(ALERT);
    }
    let hold = strip.render(&mut pixels, &seqs, now);
    write_to_strip(&pixels);

    let event = match hold {
        Hold::Changing => with_timeout(Duration::from_millis(16), events.receive()).await.ok(),
        Hold::For(ms) => {
            with_timeout(Duration::from_millis(ms.get().into()), events.receive()).await.ok()
        }
        Hold::Forever => Some(events.receive().await),
    };
    if let Some(Event::Alert) = event {
        raise_alert(&mut seqs, &mut strip, Instant::now().as_millis());
    }
}
```

An event is handled at once and drawn in the next pass of the loop, so the strip never waits out an old hold.

## Logging with defmt

With the `defmt` feature, everything the crate returns can be logged with [defmt](https://defmt.ferrous-systems.com): `Hold`, `Sample`, `Color`, `SequenceError` and `StripFull`.

```toml
[dependencies]
strip-sequencer = { version = "0.1", features = ["defmt"] }
```
