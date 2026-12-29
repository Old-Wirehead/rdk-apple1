//! Files saved by Windows Notepad as « UTF-8 with BOM » (#10).

#[test]
fn assembler_source_with_bom() {
    let src = "  .org $0300\r\n  LDA #$41\r\n  RTS\r\n";
    let with = apple1_core::asm6502::assemble_text(&format!("\u{feff}{src}"), None, &[]);
    assert!(with.is_ok(), "a BOM must not be an error on line 1");
}
