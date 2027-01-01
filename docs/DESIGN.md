# Design

**strip-sequencer** turns the description of an animation and the time into the pixels of an addressable LED strip. It writes the colors into an array, and says when they next change. It is a `no_std` crate with no heap, no floating point, no `unsafe` and no required dependencies.

This document explains why the crate works the way it does, for anyone who wants to change it or judge whether it fits. A reason that concerns a single declaration is in that declaration's rustdoc, and how the crate is used is in [FEATURES.md](FEATURES.md).

Part 1 starts from the problem and works out the mechanism that solves it. Part 2 gives the decisions involved in building that mechanism as a Rust crate for small microcontrollers.

## Contents

- [Part 1: The mechanism](#part-1-the-mechanism)
  - [The problem](#the-problem)
  - [A sequence is a lookup table](#a-sequence-is-a-lookup-table)
  - [One number for space](#one-number-for-space)
  - [Off the ends of the timeline](#off-the-ends-of-the-timeline)
  - [The hold](#the-hold)
  - [A function in place of the sequence](#a-function-in-place-of-the-sequence)
  - [One frame](#one-frame)
  - [Non-goals](#non-goals)
- [Part 2: The decisions](#part-2-the-decisions)
  - [Priorities](#priorities)
  - [Time](#time)
  - [Sequences](#sequences)
  - [The sequencer](#the-sequencer)
  - [Who holds what](#who-holds-what)
  - [Segments](#segments)
  - [The strip](#the-strip)
  - [Color](#color)
  - [The pixels](#the-pixels)
  - [The Rust around it](#the-rust-around-it)

## Part 1: The mechanism

### The problem

The obvious way to animate a strip is a loop that changes the pixels a little, sends them, and waits a little. It works, and it goes wrong in four ways:

- **It drifts.** Sending the pixels and everything else the device does adds to each wait, so a blink of one second lasts a little more than a second, and two animations that started together come apart.
- **It cannot be moved.** The picture exists only as the result of every step before it, so pausing it, starting it in the middle or running it from the other end each takes code of its own.
- **Every effect is a program.** A comet, a rainbow and a wipe share nothing, and each keeps its own state, often a number for every pixel.
- **The device cannot sleep.** A loop that does not know when the next change comes has to keep running to find out.

All four have one cause: each frame is made from the frame before it. **strip-sequencer** makes every frame from the time alone.

### A sequence is a lookup table

A **sequence** describes color against a timeline. You can point at any place on the timeline and ask what color is there. Here is one of three steps, each a fade of 500 ms:

```text
        0 ms         500 ms       1000 ms      1500 ms
        |------------|------------|------------|
        [ red→green ][ green→blue ][ blue→red  ]

               ^
               300 ms: 60% of the way from red to green
```

Ask at 300 ms, and the answer is 60% of the way from red to green. Ask again a week later, and it is the same. The sequence holds no state, so it can sit in flash.

The place you point at is the **playhead**, in milliseconds from the start of the sequence. A **sequencer** supplies it. While the sequencer plays, the playhead is the time now minus the time it started. Otherwise the playhead stands still.

This is what the loop could not do:

- **Nothing drifts.** A late frame shows the color for the time it is drawn, so lateness costs that one frame and nothing after it. Two animations started at the same moment stay together, because each looks up the time and neither counts frames.
- **A pause costs nothing.** Pausing keeps the playhead where it is, and playing again moves the start forward by the length of the pause.
- **The playhead can be an input.** A sequencer that is never played has a playhead the application sets, and a progress bar is a playhead set from a percentage.
- **Different pixels can look at different places on the same timeline.** Everything that moves along the strip comes from this one, as the next section shows.

### One number for space

Say that thirty pixels should show a comet. Thirty sequencers, each started a little later than the one before, would do it, but the state would grow with the strip and nothing would tie the thirty together.

Instead all thirty share one sequence and one playhead, and each looks a little further back on the timeline than the one before it. How much further is the **pixel delay**:

```text
    playhead = 300 ms, pixel delay = 40 ms

    pixel:        0     1     2     3     4     5     6
    looks at:   300   260   220   180   140   100    60   (ms on the timeline)
                 |     |     |     |     |     |     |
                 v     v     v     v     v     v     v
              [ the same sequence, looked up at seven places ]
```

As the playhead advances, whatever the sequence does travels down the strip. The seven places are stored nowhere. Each is worked out from the one playhead when its pixel is drawn, and forgotten.

**Pixel *i* looks at `playhead − i × delay`.** The common effects are all this one formula, each with a sequence and a delay of its own. With a delay of 0 the strip is one big LED. With tens of milliseconds a wave runs along it. With a delay that spreads one whole loop over the strip, every color of a rainbow shows at once. A negative delay gives the [mirror image](#segments). [FEATURES.md](FEATURES.md#segments-and-the-pixel-delay) has a table of delays and what they look like.

A run of pixels with a sequencer and a pixel delay is a **segment**.

### Off the ends of the timeline

With a delay of 40 ms, pixel 29 looks 1160 ms behind the playhead. While the playhead is at 300 ms, that is −860 ms, before the sequence begins. So a sequence has to answer for every playhead, and what it answers depends on whether it ends.

**An endless sequence is a ring.** It has no ends to fall off. On a loop of 500 ms, −860 ms is the same place as 140 ms. That is why a rainbow on a ring of pixels has no seam.

**A finite sequence is a line, and both ends have a color:**

```text
    start_color  |======= the sequence =======|  landing_color
    ─────────────|                            |──────────────────
       "not yet"                                 "already done"
```

A wipe follows from this. Take one fade from black to green, played once, with a pixel delay. The pixels ahead of the wave have not started and show the start color, black. Those behind it have finished and show the landing color, green. Only the pixels in between are changing.

An endless sequence has neither color, since no pixel is ever before it or past it, and the builder refuses both.

### The hold

To find the color at a playhead, the crate finds the step that contains it, and with that it knows where the step ends. So every lookup returns two things: the color, and the **hold**, which is how long nothing changes. In a fade there is none, because the color is always changing.

The smallest hold among all pixels of all segments says when the strip next changes, and that is what the device sleeps on. A blink reports the time to its next edge. A wipe whose fades leave a gap between them reports the time until the next pixel starts. A paused animation never changes, and says so.

**The hold can end too early, but never too late.** Nothing changes before it has passed, but the picture can still be the same afterwards. A steady red written as an endless step of 1000 ms wakes the device every second to draw the same red, because the end of the step is all the lookup sees. Comparing the colors of the steps would avoid that, but it would cost flash and time on every lookup. A steady color does not need it: one that is [loaded and never played](FEATURES.md#solid-color) holds forever.

### A function in place of the sequence

Drawing a pixel comes down to one question: what color is at this playhead, and for how long? A segment normally puts it to its sequence, and it can put it to a function of yours instead, a **`ColorFn`**. This is the one place to plug something in.

The function answers in the same form as a sequence, a color and a hold. So everything around the question keeps working: the stagger, the overlap between segments, brightness, gamma and the sleep.

A function can also change where a pixel looks, because it can ask a sequence about another playhead than the one it was given. Twinkle needs every pixel to flash at a moment of its own, which sounds like state for every pixel. Instead it is a sequence that flashes once in its loop, asked about each pixel's playhead minus a hash of its index. The price is that such a function names its sequence, while a segment without a function shows whatever its sequencer has loaded.

### One frame

A **strip** holds a list of segments. `render()` draws one frame:

1. Clear the pixels to black.
2. For each segment in the list, and each of its pixels: work out the playhead, look up the color, apply brightness and gamma, and write the bytes.
3. Return the smallest hold.

**A frame depends on the segments, their sequencers and the time, and on nothing else.** Nothing is left over from the last frame, so a test calls `render()` with any time it likes and compares the pixels. Between two calls the crate does not run at all.

**Segments may overlap, and the later one wins.** To flash an alert over a breathing background, add a second segment. While it is there it covers the first, and when it is removed the background is where it would have been all along, because nothing interrupted it.

### Non-goals

**A feature belongs in the crate only if it needs something that exists only inside `render()`**: a pixel's place on the timeline, a color before it is cut to 8 bits, the order of painting, or the time of the next change. Everything else is a recipe. By that rule, or for the reason given, these are left out:

- **Reading the clock and driving the hardware.** The time goes in as a number and the colors come out as bytes, so a host test runs exactly the code the device runs.
- **Single LEDs.** With one pixel there is no place on the strip to compute, and [rgb-sequencer](https://github.com/HybridChild/rgb-sequencer) gives an LED 16-bit output and a lifecycle of its own.
- **State for each pixel.** The size of the crate's own data does not depend on the length of the strip. An effect that builds on its own last frame, such as heat rising through a fire, keeps that memory in the application. Often it needs none, because a fire can be drawn from the time and a hash.
- **Blending and transparency.** A `ColorFn` can already blend two sequences with `Color::lerp()`. In the strip, every color would have to carry an alpha.
- **Matrices.** A `ColorFn` gets the index of its pixel, and can turn it into a row and a column.
- **Playlists, and sequences that lead into others.** The application loads the next sequence when the last one has finished. Which one comes next is its decision.
- **Fading in from the color that is showing.** It takes [one fade built at run time](FEATURES.md#fading-to-a-new-color).
- **Limiting power.** The application can add up the pixels after `render()` and lower the brightness, and only it knows the supply.
- **Palettes looked up at run time.** A step holds its color. To change the colors of a sequence, build it again.
- **An endless sequence that waits in a start color until it reaches each pixel.** In an endless sequence a playhead before 0 wraps, and the static gradient, twinkle and `seek()` all depend on that.
- **Linear output.** [Gamma](#color) is part of what a color means here. A chip or a driver that applies a curve of its own would bend every level twice.
- **More than 8 bits per channel in the pixels.** The 16 bits inside the crate are for blending, and 8 is what the common chips take.
- **A hook for drawing into the pixels.** What it drew would miss the stagger, brightness, gamma and the hold, and a `ColorFn` gets all four. The pixels are the application's own, so it can still draw in them after `render()`.

## Part 2: The decisions

### Priorities

When two good properties pull against each other, the higher one wins. Each has a price.

1. **Every pixel shows what the description says for this instant**, in the first frame and in a late one, before the start and after the end, and whichever way the animation runs. The price is a 64-bit clock, which an application with a 32-bit tick has to extend.
2. **There is one mechanism, no list of effects, and one build of the crate.** The price is that the crate remembers nothing about a pixel, so an effect that builds on its own last frame keeps that memory in the application, and that every color carries a white channel, whether or not the strip has one.
3. **A malformed animation does not compile, and nothing in the frame loop can fail.** The price is two ways to finish a builder: `build_const()` and `build()`.
4. **The cost of a frame is bounded, low on a Cortex-M0, and measured.** Drawing 60 fading pixels takes an RP2040 [0.2 ms](../reports/rp2040_benchmarks.md#optimized-for-size) when built for size, where sending them to a WS2812 takes 1.8 ms. The price is arithmetic written by hand, in place of a 64-bit remainder and a division by 65535.
5. **Flash and RAM are spent on the properties above.** Channels of 16 bits, for example, make a step [16 bytes](../reports/binary_report.md#data).

### Time

**A clock reading is a `u64` of milliseconds, passed in as `now`.** A 32-bit count of milliseconds wraps after 49.7 days, and an animation left running gets there. A 64-bit one never does, so the crate has no wrap to handle, and it is what Rust's embedded clocks hand out. The price is that a platform with a 32-bit tick has to [extend it](FEATURES.md#the-clock).

**A playhead is an `i32`, with a sign because pixels look [before the start](#off-the-ends-of-the-timeline) of the timeline.** In 32 bits the pixel loop is cheap on every core. The price is a limit: a sequence, or one loop of an endless one, lasts at most 2^29 ms, about 6.2 days, and a pixel lags by at most 2.3 hours, so that every sum of the two fits.

**Clock arithmetic wraps**, so no value of `now` can make a call panic. A clock that steps back moves the animation back by as much.

**Never make time generic.** A trait for instants and durations looks portable, but every lookup is in integer milliseconds, so the trait only adds a conversion. A `const fn` cannot call a trait method, so no sequence could be a `static`. Platform durations are unsigned, and pixels look before the start. The orphan rule would also make every platform wrap its time types in types of its own.

**Never store a clock in a sequencer.** Two calls to `play()` in a row would get different readings, and the two animations would be out of step for good. The reference would also give the sequencer a lifetime.

**Units are bare integers with `_ms` names**, such as `pixel_delay_ms()`. A type for milliseconds would make every call wrap its reading, to guard against a mistake that shows in the first frame.

### Sequences

**A sequence is one struct in two forms.** `SequenceBuf<N>` holds up to `N` steps, and `Sequence` is the same struct with the capacity left out of its type, as `[T]` is to `[T; N]`. Everything that plays or draws a sequence takes a `&Sequence`. So a blink takes no more flash than its two steps need, the lookup is compiled once, and any sequencer plays any sequence. The price is a second type name.

**The rules are checked when a sequence is built, and never again.** The builder is the only thing that can put steps in a sequence, so every lookup can rely on them. Every method of the builder is a `const fn`. In a `static`, `build_const()` turns a broken rule into a compile error that names it. `build()` checks a sequence made from user input, and returns the rule as a `SequenceError`. The price is two ways to finish a builder, and that nothing stops a call to `build_const()` at run time, where it panics.

**A sequencer borrows a `static` sequence, and owns one built at run time.** Most sequences are known at compile time and sit in flash already, and copying them would put them in RAM as well. One built at run time cannot usefully be borrowed, because it could then never change for as long as the sequencer lives. So the sequencer's type says how much room it keeps to own one, and the default, `NoStorage`, keeps none and costs nothing. The price is that type parameter, and that all sequencers in an array get the same room.

**A borrowed sequence is `&'static`.** Whatever a shorter borrow could serve, owning serves as well, and no type in the crate needs a lifetime.

### The sequencer

**It has one bit of state: the playhead follows the clock, or it stands still.** Paused and never played are the same condition, and whether an animation has finished is a question about the [segment](#segments). With no other states there is no call that is wrong to make, so none of them can fail.

**The state carries its time.** While playing, that is the clock reading at which the playhead was 0. Otherwise it is where the playhead stands. An enum holds one or the other, so there is never a second time that is out of date.

**It cannot be copied.** `let mut seq = seqs[MAIN]` looks like a way to shorten the lines after it, and whatever was then done to `seq` would never reach the strip. Without `Copy` it does not compile, and `&mut seqs[MAIN]` does what was meant.

**With nothing loaded, the playhead runs all the same.** A `ColorFn` that draws from the time alone then needs no sequence to keep it going.

### Who holds what

**The application holds the sequencers in an array, and a segment names one by its place there.** `render()` is handed the array. It follows that:

- **The two kinds of call are in the types.** A control call, such as `play()`, takes `&mut`, and `render()` takes everything but the pixels by `&`. The compiler therefore keeps a control call out of the middle of a frame.
- **Everything is plain data.** The strip, the sequencers and the pixels fit in one struct, which can live in a `static` behind a lock, in an RTIC resource or in an Embassy task.
- **`render()` lists everything a frame depends on**, which is what makes a frame easy to test.

The price is an argument more in `render()` and `finished()`, and that a segment can name a place that is not in the array. Such a segment is not drawn, which shows in the first frame.

**Never let a segment hold a reference to its sequencer.** It is the first design that comes to mind, and it would drop the argument. But the application has to change a sequencer while the segment points at it, so each one would need a `Cell`. Every control call would then take `&self`, no strip could be shared with an interrupt, and no struct could hold a strip beside its own sequencers.

**The strip does not own the sequencers either.** Segments on two strips can show one sequencer, and then the two run in step and pause together.

**The place is a plain `usize`.** A type for it would have to be made at every use, and the one mistake it could catch, a name that belongs to another array, shows in the first frame. The guide gives each place a constant instead.

### Segments

**A segment is known on the strip by its sequencer.** The application has a name for the sequencer already, because it has to start it. So `remove(ALERT)` and `finished(ALERT, …)` need no handle and no search. The price is that segments sharing a sequencer are removed together, and that a segment changed under an overlay goes on top of it until the overlay is added again.

**A run of pixels is a range, as in `15..30`.** Its ends are `usize`, like the length of an array, so nothing has to be cast, and a count cannot be mistaken for an end.

**A segment is described in one expression, and cannot be changed on the strip.** Each setting is a method that returns the segment, and dropping the result is a warning. To change a segment, the application removes it and adds another, which costs nothing, because a segment holds no state of the animation.

**Finished is asked of the pixels, not of the sequencer.** With a stagger the last pixel is `(count − 1) × delay` behind, so when the playhead passes the end of a wipe, most of the wipe is still to come. The segment is finished when every pixel holds forever, which is also right for a `ColorFn`, whose end cannot be calculated.

**Holding still is not finishing.** A paused segment holds forever too, and so does a static gradient, and removing either would blank the strip. Only a sequencer that is playing a finite sequence can finish.

**The strip never removes a finished segment by itself.** An alert that has flashed three times should go, and a wipe should stay and keep the strip lit. Nothing about the two segments tells them apart, so the application decides. The price is a check in the frame loop for each overlay.

**A negative delay is the mirror image of the positive one.** The last pixel leads, and pixel 0 is the furthest behind. Never use a negative number in `playhead − i × delay` as it is: every pixel after the first would look ahead of the playhead, and a wipe would start with most of its pixels past the end.

**A delay is given in milliseconds, or as a total to spread, and kept to 1/256 ms.** Milliseconds per pixel are a speed, and look the same on a strip of any length. A total is a fit, and puts one loop across the segment whatever its length. The fraction matters for the total. A loop of 1000 ms over a ring of 30 pixels gives each pixel 33.33 ms. In whole milliseconds the last pixel would be 43 ms from the first, where all other neighbors are 33 ms apart, and that shows as a seam. The price is that a delay with a fraction can only be given as a total.

**A delay that is too long is clamped, not refused.** An error would put a check on every segment, for a delay of hours that no strip needs.

**A `ColorFn` is a plain `fn`, not a closure.** One strip holds segments of every kind in one array. For a closure with captures, each segment would need a reference to a trait object, or the strip a type parameter. The price is that a function with settings keeps them in a `static`.

### The strip

**Brightness belongs to the strip, never to a segment or a sequencer.** It is applied together with gamma, so there is one number to look at when a pixel is dimmer than expected. The price is that two regions of one strip cannot be dimmed independently at run time. An animation that should always be dim is written in dimmer colors.

**The hold is an enum: `Changing`, `For(ms)` or `Forever`.** The application has something different to do in each case, and `match` makes sure that it does. `For` holds a `NonZeroU32`, because on some hardware a timer that is set to 0 never goes off. The variants are in order of urgency, so the smallest hold is their `min()`.

**Never add a flag that says nothing has changed.** It looks free, since the hold already says when the next change comes. But starting a sequencer or adding a segment changes the picture before the hold has passed, so the flag would need a change counter on everything that can be changed. The application made each of those calls, so it knows already.

**Only `add()` can fail.** A full list is a mistake in the code or a condition to handle, and only the application knows which, so `add()` returns a `Result` and ignoring it is a warning. The price is an `unwrap()` where the segments are fixed. Everything in the frame loop has a defined result instead: a segment that runs past the end of the strip is clipped, and removing one that is not there does nothing.

**The number of segments has a default.** Each takes [16 bytes](../reports/binary_report.md#data) on a 32-bit target, so room for four is cheap enough that most applications never have to think about it.

### Color

**A channel has 16 bits, and only the pixels have 8.** A slow fade between two dim colors crosses few 8-bit levels, and rounding on the way would show.

**Every color has a white channel, and the pixels decide whether it is sent.** Strips such as the SK6812 have a white LED in every pixel, and white is set, faded and dimmed like the other three. Pixels of four bytes receive it, and pixels of three leave it out, so one firmware can drive a strip of each kind. The price falls on strips that have no white LED. It is 4 bytes for every step, and a fourth channel to blend in every fade: in the [scenarios of the benchmark](../tools/benchmark/README.md#the-scenarios), a frame takes an RP2040 1 to 10% longer than with white taken out of `Color`.

**Never make white a cargo feature.** It looks like the way to spare RGB strips that price. But cargo turns a feature on for the whole program as soon as one crate asks for it, so the type behind every color would change under code that never asked. Every test and every measurement would also have to be made twice.

**White is never invented.** Moving the common part of red, green and blue over to white looks like one line of code, but the white LED has a color of its own, usually warmer, so the hue shifts by an amount that depends on the strip. An application that wants it can do it on the colors it builds, and tune it by eye. For the same reason `Color::hsv()` leaves white at 0.

**The channels of a color are private.** `Color { r: 255, g: 0, b: 0 }` would read as full red, and at 16 bits it is too dim to see. Every color comes from a function that says what its numbers are.

**Gamma is always applied, after blending.** The eye sees a change in dim light far better than the same change in bright light. A fade that is even in emitted light seems to stay bright for most of its length and then snap off near the bottom. A table of 256 bytes bends every level onto a curve the eye reads as even. The price is at the dim end, where neighboring levels come out the same.

**Brightness is applied before gamma, so the knob is even to the eye as well.** A brightness of 128 looks about half as bright as 255. Applied after gamma, 128 would halve the light, which still looks about three quarters as bright, and most of the effect would be crowded in at the bottom of the range. The price is that it moves every color toward the dim end, where [dim colors go dark](FEATURES.md#brightness-and-gamma) and mixed ones shift in hue.

### The pixels

**The pixels belong to the application, and `render()` borrows them.** They are the only thing that grows with the strip, and the driver needs them too. Because the strip does not hold them, two buffers can take turns while a DMA channel sends one.

**Their number is part of the type of the strip.** A buffer of another length does not compile, so nothing in the frame loop has to compare the two. The price is that the length of a strip is fixed when compiling, and that strips of different lengths each get a copy of `render()`.

**A pixel is `[u8; 3]` or `[u8; 4]`, in the order red, green, blue and white.** Chips disagree about the order: a WS2812 takes green first. But the order is the last step on the way out and has nothing to do with color, so it belongs to the driver.

**Never add a trait for pixel types.** It would let `render()` write the type a driver wants. But Rust's drivers take an iterator, so [one `map()`](FEATURES.md#sending-the-pixels) converts each pixel on its way out, without a second buffer. The trait would add a type parameter to `render()` and tie the crate to the version of a driver interface.

### The Rust around it

**No cargo feature changes what the crate does.** There is one build to test, to measure and to document. The only feature, `defmt`, derives `defmt::Format` for the types the crate returns.

**Nothing but `build_const()` can panic in a release build.** Each check that ends in a panic costs flash, and adds a way to fail to a loop that should have none. So divisors are `NonZeroU32`, and steps and segments are reached through iterators or `get()`. The binary analyzer fails if a panic is linked. The price is a fallback here and there for a case that cannot occur. Debug builds keep Rust's overflow checks, so every test also checks that the arithmetic fits.

**There is no floating point, not even at compile time.** Many Cortex-M parts would link a software implementation of it. Integers also give the same result everywhere, so the tests can compare whole frames with recorded hashes.

**It divides neither in 64 bits nor by 65535.** The first is a library call on every Cortex-M, and on a Cortex-M0 the second is one too, for every channel of every fading pixel. A loop position is found by long division in 32 bits, which takes the same time however long the device has been running, and a blend divides with an addition and a shift.

**The frames are those of [StripSequencer](https://github.com/HybridChild/StripSequencer), byte for byte.** That is the C++ library with the same mechanism, and the hashes it has recorded for its recipes test this crate against an implementation that is known to be right. The price is that a change to the arithmetic, to gamma or to `Color::hsv()` has to be made in both.

**Never share the arithmetic with rgb-sequencer.** The two crates look alike, but that one blends on a scale of 32768 and this one on 65535. Either would have to change its output to fit the other.
