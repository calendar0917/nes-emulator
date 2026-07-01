mod cpu;

fn main() {
    println!("=== NES Emulator — CPU 指令测试 ===\n");

    // Load/Store 系列
    test_lda_immediate();
    test_lda_zero_page();
    test_lda_absolute();
    test_sta_zero_page();
    test_sta_absolute();

    // LDX / LDY
    test_ldx_immediate();
    test_ldy_zero_page();

    // 寄存器传输
    test_tax();
    test_txa();
    test_txs_no_flags();
    test_tsx();

    // 算术
    test_adc_simple();
    test_adc_with_carry();
    test_sbc_simple();

    // 比较
    test_cmp();
    test_cpx();
    test_cpy();

    // 递增/递减
    test_inx();
    test_dex();
    test_iny();
    test_dey();
    test_inc_memory();
    test_dec_memory();

    // 逻辑
    test_ora();
    test_and();
    test_eor();

    // 移位
    test_asl_accumulator();
    test_lsr_accumulator();
    test_rol();
    test_ror();

    // 跳转和分支
    test_jmp_absolute();
    test_jsr_rts();
    test_beq_taken();
    test_beq_not_taken();
    test_bne();
    test_bcc();
    test_bcs();

    // 栈操作
    test_pha_pla();
    test_php_plp();

    // 标志位
    test_sec_clc();
    test_sei_cli();
    test_sed_cld();
    test_clv();
    test_bit();

    // NOP
    test_nop();

    println!("\n🎉 全部测试通过！");
}

// ============================================================
// 辅助函数
// ============================================================

fn make_cpu() -> cpu::Cpu {
    let mut cpu = cpu::Cpu::new();
    cpu.pc = 0x8000;
    cpu
}

fn run(cpu: &mut cpu::Cpu) {
    cpu.step();
}

// ============================================================
// LDA
// ============================================================
fn test_lda_immediate() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x8000, 0xA9); // LDA #$42
    cpu.write_byte(0x8001, 0x42);
    run(&mut cpu);
    assert_eq!(cpu.a, 0x42);
    assert!(!cpu.get_flag(cpu::FLAG_Z));
    assert!(!cpu.get_flag(cpu::FLAG_N));
    println!("✅ LDA Immediate");
}

fn test_lda_zero_page() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x0010, 0xAB);
    cpu.write_byte(0x8000, 0xA5); // LDA $10
    cpu.write_byte(0x8001, 0x10);
    run(&mut cpu);
    assert_eq!(cpu.a, 0xAB);
    assert!(cpu.get_flag(cpu::FLAG_N)); // bit7 = 1
    println!("✅ LDA Zero Page");
}

fn test_lda_absolute() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x1234, 0x00);
    cpu.write_byte(0x8000, 0xAD); // LDA $1234
    cpu.write_byte(0x8001, 0x34);
    cpu.write_byte(0x8002, 0x12);
    run(&mut cpu);
    assert_eq!(cpu.a, 0x00);
    assert!(cpu.get_flag(cpu::FLAG_Z));
    println!("✅ LDA Absolute");
}

// ============================================================
// STA
// ============================================================
fn test_sta_zero_page() {
    let mut cpu = make_cpu();
    cpu.a = 0x77;
    cpu.write_byte(0x8000, 0x85); // STA $20
    cpu.write_byte(0x8001, 0x20);
    run(&mut cpu);
    assert_eq!(cpu.read_byte(0x0020), 0x77);
    println!("✅ STA Zero Page");
}

fn test_sta_absolute() {
    let mut cpu = make_cpu();
    cpu.a = 0xCC;
    cpu.write_byte(0x8000, 0x8D); // STA $5678
    cpu.write_byte(0x8001, 0x78);
    cpu.write_byte(0x8002, 0x56);
    run(&mut cpu);
    assert_eq!(cpu.read_byte(0x5678), 0xCC);
    println!("✅ STA Absolute");
}

// ============================================================
// LDX / LDY
// ============================================================
fn test_ldx_immediate() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x8000, 0xA2); // LDX #$88
    cpu.write_byte(0x8001, 0x88);
    run(&mut cpu);
    assert_eq!(cpu.x, 0x88);
    assert!(cpu.get_flag(cpu::FLAG_N));
    println!("✅ LDX Immediate");
}

fn test_ldy_zero_page() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x0030, 0x7F);
    cpu.write_byte(0x8000, 0xA4); // LDY $30
    cpu.write_byte(0x8001, 0x30);
    run(&mut cpu);
    assert_eq!(cpu.y, 0x7F);
    assert!(!cpu.get_flag(cpu::FLAG_N));
    println!("✅ LDY Zero Page");
}

// ============================================================
// 寄存器传输
// ============================================================
fn test_tax() {
    let mut cpu = make_cpu();
    cpu.a = 0x00;
    cpu.write_byte(0x8000, 0xAA); // TAX
    run(&mut cpu);
    assert_eq!(cpu.x, 0x00);
    assert!(cpu.get_flag(cpu::FLAG_Z));
    println!("✅ TAX (Z flag)");
}

fn test_txa() {
    let mut cpu = make_cpu();
    cpu.x = 0x01;
    cpu.write_byte(0x8000, 0x8A); // TXA
    run(&mut cpu);
    assert_eq!(cpu.a, 0x01);
    assert!(!cpu.get_flag(cpu::FLAG_Z));
    println!("✅ TXA");
}

fn test_txs_no_flags() {
    let mut cpu = make_cpu();
    cpu.x = 0xFF;
    // 先设一些标志位
    cpu.set_flag(cpu::FLAG_Z, true);
    cpu.set_flag(cpu::FLAG_N, true);
    cpu.write_byte(0x8000, 0x9A); // TXS
    run(&mut cpu);
    assert_eq!(cpu.sp, 0xFF);
    // TXS 不应该改变标志位！
    assert!(cpu.get_flag(cpu::FLAG_Z));
    assert!(cpu.get_flag(cpu::FLAG_N));
    println!("✅ TXS (no flags changed)");
}

fn test_tsx() {
    let mut cpu = make_cpu();
    cpu.sp = 0x80;
    cpu.write_byte(0x8000, 0xBA); // TSX
    run(&mut cpu);
    assert_eq!(cpu.x, 0x80);
    assert!(cpu.get_flag(cpu::FLAG_N)); // $80 bit7 = 1
    println!("✅ TSX");
}

// ============================================================
// ADC / SBC
// ============================================================
fn test_adc_simple() {
    let mut cpu = make_cpu();
    cpu.a = 0x05;
    cpu.write_byte(0x8000, 0x69); // ADC #$03
    cpu.write_byte(0x8001, 0x03);
    run(&mut cpu);
    assert_eq!(cpu.a, 0x08);
    assert!(!cpu.get_flag(cpu::FLAG_C));
    assert!(!cpu.get_flag(cpu::FLAG_V));
    println!("✅ ADC simple (5+3=8)");
}

fn test_adc_with_carry() {
    let mut cpu = make_cpu();
    cpu.a = 0xFF;
    cpu.set_flag(cpu::FLAG_C, false);
    cpu.write_byte(0x8000, 0x69); // ADC #$01
    cpu.write_byte(0x8001, 0x01);
    run(&mut cpu);
    assert_eq!(cpu.a, 0x00);
    assert!(cpu.get_flag(cpu::FLAG_C)); // 进位
    assert!(cpu.get_flag(cpu::FLAG_Z));
    println!("✅ ADC overflow (FF+1=00,C=1)");
}

fn test_sbc_simple() {
    let mut cpu = make_cpu();
    cpu.a = 0x08;
    cpu.set_flag(cpu::FLAG_C, true); // C=1 表示没有借位
    cpu.write_byte(0x8000, 0xE9); // SBC #$03
    cpu.write_byte(0x8001, 0x03);
    run(&mut cpu);
    assert_eq!(cpu.a, 0x05);
    assert!(cpu.get_flag(cpu::FLAG_C)); // 没有借位
    println!("✅ SBC simple (8-3=5)");
}

// ============================================================
// CMP / CPX / CPY
// ============================================================
fn test_cmp() {
    let mut cpu = make_cpu();
    cpu.a = 0x42;
    cpu.write_byte(0x8000, 0xC9); // CMP #$42
    cpu.write_byte(0x8001, 0x42);
    run(&mut cpu);
    assert!(cpu.get_flag(cpu::FLAG_Z)); // 相等
    assert!(cpu.get_flag(cpu::FLAG_C)); // A >= M
    println!("✅ CMP (equal)");
}

fn test_cpx() {
    let mut cpu = make_cpu();
    cpu.x = 0x10;
    cpu.write_byte(0x8000, 0xE0); // CPX #$20
    cpu.write_byte(0x8001, 0x20);
    run(&mut cpu);
    assert!(!cpu.get_flag(cpu::FLAG_C)); // X < M
    assert!(cpu.get_flag(cpu::FLAG_N)); // 负数
    println!("✅ CPX (less than)");
}

fn test_cpy() {
    let mut cpu = make_cpu();
    cpu.y = 0x50;
    cpu.write_byte(0x8000, 0xC0); // CPY #$10
    cpu.write_byte(0x8001, 0x10);
    run(&mut cpu);
    assert!(cpu.get_flag(cpu::FLAG_C)); // Y > M
    println!("✅ CPY (greater than)");
}

// ============================================================
// INC / DEC / INX / DEX / INY / DEY
// ============================================================
fn test_inx() {
    let mut cpu = make_cpu();
    cpu.x = 0x7F;
    cpu.write_byte(0x8000, 0xE8); // INX
    run(&mut cpu);
    assert_eq!(cpu.x, 0x80);
    assert!(cpu.get_flag(cpu::FLAG_N));
    println!("✅ INX");
}

fn test_dex() {
    let mut cpu = make_cpu();
    cpu.x = 0x01;
    cpu.write_byte(0x8000, 0xCA); // DEX
    run(&mut cpu);
    assert_eq!(cpu.x, 0x00);
    assert!(cpu.get_flag(cpu::FLAG_Z));
    println!("✅ DEX");
}

fn test_iny() {
    let mut cpu = make_cpu();
    cpu.y = 0xFF;
    cpu.write_byte(0x8000, 0xC8); // INY
    run(&mut cpu);
    assert_eq!(cpu.y, 0x00);
    assert!(cpu.get_flag(cpu::FLAG_Z));
    println!("✅ INY (wrap)");
}

fn test_dey() {
    let mut cpu = make_cpu();
    cpu.y = 0x00;
    cpu.write_byte(0x8000, 0x88); // DEY
    run(&mut cpu);
    assert_eq!(cpu.y, 0xFF);
    assert!(cpu.get_flag(cpu::FLAG_N));
    println!("✅ DEY (wrap)");
}

fn test_inc_memory() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x0010, 0x41);
    cpu.write_byte(0x8000, 0xE6); // INC $10
    cpu.write_byte(0x8001, 0x10);
    run(&mut cpu);
    assert_eq!(cpu.read_byte(0x0010), 0x42);
    println!("✅ INC memory");
}

fn test_dec_memory() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x0010, 0x01);
    cpu.write_byte(0x8000, 0xC6); // DEC $10
    cpu.write_byte(0x8001, 0x10);
    run(&mut cpu);
    assert_eq!(cpu.read_byte(0x0010), 0x00);
    assert!(cpu.get_flag(cpu::FLAG_Z));
    println!("✅ DEC memory");
}

// ============================================================
// 逻辑
// ============================================================
fn test_ora() {
    let mut cpu = make_cpu();
    cpu.a = 0b1010_0000;
    cpu.write_byte(0x8000, 0x09); // ORA #$0F
    cpu.write_byte(0x8001, 0x0F);
    run(&mut cpu);
    assert_eq!(cpu.a, 0xAF);
    assert!(cpu.get_flag(cpu::FLAG_N));
    println!("✅ ORA");
}

fn test_and() {
    let mut cpu = make_cpu();
    cpu.a = 0b1111_0000;
    cpu.write_byte(0x8000, 0x29); // AND #$0F
    cpu.write_byte(0x8001, 0x0F);
    run(&mut cpu);
    assert_eq!(cpu.a, 0x00);
    assert!(cpu.get_flag(cpu::FLAG_Z));
    println!("✅ AND (result zero)");
}

fn test_eor() {
    let mut cpu = make_cpu();
    cpu.a = 0xFF;
    cpu.write_byte(0x8000, 0x49); // EOR #$FF
    cpu.write_byte(0x8001, 0xFF);
    run(&mut cpu);
    assert_eq!(cpu.a, 0x00);
    assert!(cpu.get_flag(cpu::FLAG_Z));
    println!("✅ EOR");
}

// ============================================================
// 移位
// ============================================================
fn test_asl_accumulator() {
    let mut cpu = make_cpu();
    cpu.a = 0b1000_0001;
    cpu.write_byte(0x8000, 0x0A); // ASL A
    run(&mut cpu);
    assert_eq!(cpu.a, 0b0000_0010);
    assert!(cpu.get_flag(cpu::FLAG_C)); // bit7 移出 = 1
    println!("✅ ASL accumulator");
}

fn test_lsr_accumulator() {
    let mut cpu = make_cpu();
    cpu.a = 0b0000_0011;
    cpu.write_byte(0x8000, 0x4A); // LSR A
    run(&mut cpu);
    assert_eq!(cpu.a, 0b0000_0001);
    assert!(cpu.get_flag(cpu::FLAG_C)); // bit0 移出 = 1
    println!("✅ LSR accumulator");
}

fn test_rol() {
    let mut cpu = make_cpu();
    cpu.a = 0b1000_0000;
    cpu.set_flag(cpu::FLAG_C, true);
    cpu.write_byte(0x8000, 0x2A); // ROL A
    run(&mut cpu);
    assert_eq!(cpu.a, 0b0000_0001);
    assert!(cpu.get_flag(cpu::FLAG_C)); // old bit7 → C
    println!("✅ ROL");
}

fn test_ror() {
    let mut cpu = make_cpu();
    cpu.a = 0b0000_0001;
    cpu.set_flag(cpu::FLAG_C, true);
    cpu.write_byte(0x8000, 0x6A); // ROR A
    run(&mut cpu);
    assert_eq!(cpu.a, 0b1000_0000);
    assert!(cpu.get_flag(cpu::FLAG_C)); // old bit0 → C
    println!("✅ ROR");
}

// ============================================================
// 跳转和分支
// ============================================================
fn test_jmp_absolute() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x8000, 0x4C); // JMP $9000
    cpu.write_byte(0x8001, 0x00);
    cpu.write_byte(0x8002, 0x90);
    run(&mut cpu);
    assert_eq!(cpu.pc, 0x9000);
    println!("✅ JMP absolute");
}

fn test_jsr_rts() {
    let mut cpu = make_cpu();
    cpu.sp = 0xFD;
    cpu.write_byte(0x8000, 0x20); // JSR $9000
    cpu.write_byte(0x8001, 0x00);
    cpu.write_byte(0x8002, 0x90);
    // 在 $9000 处放 RTS
    cpu.write_byte(0x9000, 0x60); // RTS
    run(&mut cpu); // 执行 JSR
    assert_eq!(cpu.pc, 0x9000); // 跳到了 $9000
    run(&mut cpu); // 执行 RTS
    assert_eq!(cpu.pc, 0x8003); // 回到 JSR 后面
    println!("✅ JSR + RTS");
}

fn test_beq_taken() {
    let mut cpu = make_cpu();
    cpu.set_flag(cpu::FLAG_Z, true);
    cpu.write_byte(0x8000, 0xF0); // BEQ +5
    cpu.write_byte(0x8001, 0x05);
    run(&mut cpu);
    assert_eq!(cpu.pc, 0x8007); // 8000 + 2 + 5 = 8007
    println!("✅ BEQ (taken)");
}

fn test_beq_not_taken() {
    let mut cpu = make_cpu();
    cpu.set_flag(cpu::FLAG_Z, false);
    cpu.write_byte(0x8000, 0xF0); // BEQ +5
    cpu.write_byte(0x8001, 0x05);
    run(&mut cpu);
    assert_eq!(cpu.pc, 0x8002); // 不跳转，跳过两个字节
    println!("✅ BEQ (not taken)");
}

fn test_bne() {
    let mut cpu = make_cpu();
    cpu.set_flag(cpu::FLAG_Z, false);
    cpu.write_byte(0x8000, 0xD0); // BNE -3 (向后跳)
    cpu.write_byte(0x8001, 0xFD); // -3 = $FD
    run(&mut cpu);
    assert_eq!(cpu.pc, 0x7FFF); // 8000 + 2 - 3 = 7FFF
    println!("✅ BNE backward branch");
}

fn test_bcc() {
    let mut cpu = make_cpu();
    cpu.set_flag(cpu::FLAG_C, false);
    cpu.write_byte(0x8000, 0x90); // BCC +3
    cpu.write_byte(0x8001, 0x03);
    run(&mut cpu);
    assert_eq!(cpu.pc, 0x8005);
    println!("✅ BCC (taken)");
}

fn test_bcs() {
    let mut cpu = make_cpu();
    cpu.set_flag(cpu::FLAG_C, true);
    cpu.write_byte(0x8000, 0xB0); // BCS +3
    cpu.write_byte(0x8001, 0x03);
    run(&mut cpu);
    assert_eq!(cpu.pc, 0x8005);
    println!("✅ BCS (taken)");
}

// ============================================================
// 栈
// ============================================================
fn test_pha_pla() {
    let mut cpu = make_cpu();
    cpu.a = 0x42;
    cpu.sp = 0xFD;
    cpu.write_byte(0x8000, 0x48); // PHA
    run(&mut cpu);
    assert_eq!(cpu.read_byte(0x01FD), 0x42); // 栈顶是 $42
    // 现在 PLA
    cpu.write_byte(0x8001, 0x68); // PLA
    cpu.a = 0x00;
    run(&mut cpu);
    assert_eq!(cpu.a, 0x42);
    println!("✅ PHA + PLA");
}

fn test_php_plp() {
    let mut cpu = make_cpu();
    cpu.status = 0b1010_0101; // 随意设一些标志
    cpu.write_byte(0x8000, 0x08); // PHP
    run(&mut cpu);
    // PHP 压入时 B=1, U=1
    let pushed = cpu.read_byte(0x01FD);
    assert_eq!(pushed, 0b1010_0101 | cpu::FLAG_B | cpu::FLAG_U);
    // PLP
    cpu.write_byte(0x8001, 0x28); // PLP
    cpu.status = 0x00;
    run(&mut cpu);
    // PLP 恢复时 bit5 保持 1
    assert_eq!(cpu.status & cpu::FLAG_U, cpu::FLAG_U);
    println!("✅ PHP + PLP");
}

// ============================================================
// 标志位操作
// ============================================================
fn test_sec_clc() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x8000, 0x38); // SEC
    run(&mut cpu);
    assert!(cpu.get_flag(cpu::FLAG_C));
    cpu.write_byte(0x8001, 0x18); // CLC
    run(&mut cpu);
    assert!(!cpu.get_flag(cpu::FLAG_C));
    println!("✅ SEC + CLC");
}

fn test_sei_cli() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x8000, 0x78); // SEI
    run(&mut cpu);
    assert!(cpu.get_flag(cpu::FLAG_I));
    cpu.write_byte(0x8001, 0x58); // CLI
    run(&mut cpu);
    assert!(!cpu.get_flag(cpu::FLAG_I));
    println!("✅ SEI + CLI");
}

fn test_sed_cld() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x8000, 0xF8); // SED
    run(&mut cpu);
    assert!(cpu.get_flag(cpu::FLAG_D));
    cpu.write_byte(0x8001, 0xD8); // CLD
    run(&mut cpu);
    assert!(!cpu.get_flag(cpu::FLAG_D));
    println!("✅ SED + CLD");
}

fn test_clv() {
    let mut cpu = make_cpu();
    cpu.set_flag(cpu::FLAG_V, true);
    cpu.write_byte(0x8000, 0xB8); // CLV
    run(&mut cpu);
    assert!(!cpu.get_flag(cpu::FLAG_V));
    println!("✅ CLV");
}

fn test_bit() {
    let mut cpu = make_cpu();
    cpu.a = 0xFF; // 确保 AND 结果非零
    cpu.write_byte(0x0010, 0xC0); // bit6=1, bit7=1
    cpu.write_byte(0x8000, 0x24); // BIT $10
    cpu.write_byte(0x8001, 0x10);
    run(&mut cpu);
    assert!(!cpu.get_flag(cpu::FLAG_Z)); // 0xFF & 0xC0 = 0xC0 ≠ 0 → Z=0
    assert!(cpu.get_flag(cpu::FLAG_V));
    assert!(cpu.get_flag(cpu::FLAG_N));
    println!("✅ BIT");
}

fn test_nop() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x8000, 0xEA); // NOP
    run(&mut cpu);
    assert_eq!(cpu.pc, 0x8001);
    assert_eq!(cpu.cycles, 2);
    println!("✅ NOP");
}
