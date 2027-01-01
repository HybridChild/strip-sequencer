/* Keeps the code and the tables that a frame uses next to each other.
 *
 * The flash cache of both chips has two ways of 8 KB. Code and tables that are spread over the
 * flash can fall on the same lines of it and evict each other in every frame. A frame then takes up
 * to twice as long, and how much depends on where the linker happened to put things.
 *
 * Cargo does not link again when only a linker script has changed, so run `cargo clean` after that.
 */
SECTIONS {
    .measured : ALIGN(8)
    {
        *(.text.*strip_sequencer* .rodata.*strip_sequencer*);
        *(.text.*compiler_builtins* .text.*rom_data* .text.__aeabi_*);
    } > FLASH
} INSERT BEFORE .text;

/* move .text to start /after/ it */
_stext = ALIGN(ADDR(.measured) + SIZEOF(.measured), 8);

ASSERT(SIZEOF(.measured) <= 16K, "the measured code does not fit the flash cache");
