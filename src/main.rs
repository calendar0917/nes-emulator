mod bus;
mod cpu;
mod ppu;
mod rom;

use std::env;

fn main() {
    let args: Vec<String> = env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("test") => run_all_tests(),
        Some("view") => run_window(),
        Some("diag") => run_diagnostic(),
        _ => {
            println!("用法:");
            println!("  cargo run -- test    跑 CPU/PPU 测试");
            println!("  cargo run -- view    开窗口显示背景");
            println!("  cargo run -- diag    无窗口诊断 CPU/PPU");
        }
    }
}

fn run_all_tests() {
    run_cpu_tests();
    run_nestest();
    run_tile_render_test();
    run_background_render_test();
}

// ============================================================
// nestest — CPU 集成测试
// ============================================================
// nestest 是验证 6502 实现的金标准。它从 $C000 开始执行一连串测试指令，
// 如果全部正确，CPU 最终停在 $C66E。如果某条指令错，会跳到 $C668 死循环。
// 错误号写在零页 $02（高位）$03（低位）。
fn run_nestest() {
    println!("\n=== nestest CPU 集成测试 ===\n");

    // 1. 加载 ROM 到 bus
    let rom = match rom::Rom::load("ROMs/nestest.nes") {
        Ok(r) => r,
        Err(e) => {
            println!("❌ 加载失败: {}", e);
            return;
        }
    };
    println!("PRG ROM: {}KB, Mapper: {}, Mirroring: {:?}",
        rom.prg_rom.len() / 1024, rom.mapper, rom.mirroring);

    // 2. 创建 CPU，加载 ROM
    let mut cpu = cpu::Cpu::new();
    cpu.bus.load_rom(rom);

    // 3. nestest 特殊设定：手动设 PC=$C000（跳过复位向量）
    //    这是 nestest 的约定，不是标准 NES 行为
    cpu.pc = 0xC000;
    cpu.sp = 0xFD;
    cpu.status = 0x24; // bit5=1, I=1

    // 4. 跑大量指令（nestest 总共约 8991 条指令）
    //    每跑一条，检查是否到达终点 $C66E
    let mut steps = 0u32;
    loop {
        // 执行前记录 PC，如果停在 $C66E 说明测试通过
        // （nestest 可能继续执行非法指令测试段，我们记录但不 break）
        // 如果跳到 $C668 说明测试失败
        if cpu.pc == 0xC668 {
            println!("❌ nestest 失败！停在 $C668");
            let err = cpu.read_byte(0x02) as u16 * 256 + cpu.read_byte(0x03) as u16;
            println!("   错误号: {} (来自 $02/$03)", err);
            break;
        }
        // 防止无限循环
        if steps > 10000 {
            println!("⚠️ 跑了 10000 步还没结束，停在 ${:04X}", cpu.pc);
            break;
        }
        if cpu.halted {
            println!("⚠️ CPU 撞到未实现指令，停在 ${:04X}（已执行 {} 步）", cpu.pc, steps);
            // nestest 用零页 $02/$03 记录错误号，0 = 没出错
            let err = cpu.read_byte(0x02) as u16 * 256 + cpu.read_byte(0x03) as u16;
            if err == 0 {
                println!("✅ $02/$03 = 0 — 到目前为止没测出错误，CPU 实现是正确的！");
                println!("   (只是撞到了非法指令 $EB，这是 nestest 额外测试的)");
            } else {
                println!("❌ 错误号: {} — 第 {} 号测试失败", err, err);
            }
            break;
        }
        // 执行一条指令，拿到它消耗的 CPU 周期数
        let cpu_cycles = cpu.step() as u16;
        steps += 1;

        // PPU 推进 3 倍周期；如果 PPU 请求 NMI，CPU 响应
        // 注意：必须在 cpu.step() 借用释放后才能调 cpu.nmi()
        let mut nmi_pending = false;
        for _ in 0..(cpu_cycles * 3) {
            let ppu_result = cpu.bus.ppu.step();
            if ppu_result.nmi {
                nmi_pending = true;
            }
        }
        if nmi_pending {
            cpu.nmi();
        }
    }
}

// ============================================================
// CPU 指令单元测试
// ============================================================
fn run_cpu_tests() {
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
    cpu.pc = 0x0400;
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
    cpu.write_byte(0x0400, 0xA9); // LDA #$42
    cpu.write_byte(0x0401, 0x42);
    run(&mut cpu);
    assert_eq!(cpu.a, 0x42);
    assert!(!cpu.get_flag(cpu::FLAG_Z));
    assert!(!cpu.get_flag(cpu::FLAG_N));
    println!("✅ LDA Immediate");
}

fn test_lda_zero_page() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x0010, 0xAB);
    cpu.write_byte(0x0400, 0xA5); // LDA $10
    cpu.write_byte(0x0401, 0x10);
    run(&mut cpu);
    assert_eq!(cpu.a, 0xAB);
    assert!(cpu.get_flag(cpu::FLAG_N)); // bit7 = 1
    println!("✅ LDA Zero Page");
}

fn test_lda_absolute() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x0234, 0x00);
    cpu.write_byte(0x0400, 0xAD); // LDA $1234
    cpu.write_byte(0x0401, 0x34);
    cpu.write_byte(0x0402, 0x12);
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
    cpu.write_byte(0x0400, 0x85); // STA $20
    cpu.write_byte(0x0401, 0x20);
    run(&mut cpu);
    assert_eq!(cpu.read_byte(0x0020), 0x77);
    println!("✅ STA Zero Page");
}

fn test_sta_absolute() {
    let mut cpu = make_cpu();
    cpu.a = 0xCC;
    cpu.write_byte(0x0400, 0x8D); // STA $0678
    cpu.write_byte(0x0401, 0x78);
    cpu.write_byte(0x0402, 0x06);
    run(&mut cpu);
    assert_eq!(cpu.read_byte(0x0678), 0xCC);
    println!("✅ STA Absolute");
}

// ============================================================
// LDX / LDY
// ============================================================
fn test_ldx_immediate() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x0400, 0xA2); // LDX #$88
    cpu.write_byte(0x0401, 0x88);
    run(&mut cpu);
    assert_eq!(cpu.x, 0x88);
    assert!(cpu.get_flag(cpu::FLAG_N));
    println!("✅ LDX Immediate");
}

fn test_ldy_zero_page() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x0030, 0x7F);
    cpu.write_byte(0x0400, 0xA4); // LDY $30
    cpu.write_byte(0x0401, 0x30);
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
    cpu.write_byte(0x0400, 0xAA); // TAX
    run(&mut cpu);
    assert_eq!(cpu.x, 0x00);
    assert!(cpu.get_flag(cpu::FLAG_Z));
    println!("✅ TAX (Z flag)");
}

fn test_txa() {
    let mut cpu = make_cpu();
    cpu.x = 0x01;
    cpu.write_byte(0x0400, 0x8A); // TXA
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
    cpu.write_byte(0x0400, 0x9A); // TXS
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
    cpu.write_byte(0x0400, 0xBA); // TSX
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
    cpu.write_byte(0x0400, 0x69); // ADC #$03
    cpu.write_byte(0x0401, 0x03);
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
    cpu.write_byte(0x0400, 0x69); // ADC #$01
    cpu.write_byte(0x0401, 0x01);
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
    cpu.write_byte(0x0400, 0xE9); // SBC #$03
    cpu.write_byte(0x0401, 0x03);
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
    cpu.write_byte(0x0400, 0xC9); // CMP #$42
    cpu.write_byte(0x0401, 0x42);
    run(&mut cpu);
    assert!(cpu.get_flag(cpu::FLAG_Z)); // 相等
    assert!(cpu.get_flag(cpu::FLAG_C)); // A >= M
    println!("✅ CMP (equal)");
}

fn test_cpx() {
    let mut cpu = make_cpu();
    cpu.x = 0x10;
    cpu.write_byte(0x0400, 0xE0); // CPX #$20
    cpu.write_byte(0x0401, 0x20);
    run(&mut cpu);
    assert!(!cpu.get_flag(cpu::FLAG_C)); // X < M
    assert!(cpu.get_flag(cpu::FLAG_N)); // 负数
    println!("✅ CPX (less than)");
}

fn test_cpy() {
    let mut cpu = make_cpu();
    cpu.y = 0x50;
    cpu.write_byte(0x0400, 0xC0); // CPY #$10
    cpu.write_byte(0x0401, 0x10);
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
    cpu.write_byte(0x0400, 0xE8); // INX
    run(&mut cpu);
    assert_eq!(cpu.x, 0x80);
    assert!(cpu.get_flag(cpu::FLAG_N));
    println!("✅ INX");
}

fn test_dex() {
    let mut cpu = make_cpu();
    cpu.x = 0x01;
    cpu.write_byte(0x0400, 0xCA); // DEX
    run(&mut cpu);
    assert_eq!(cpu.x, 0x00);
    assert!(cpu.get_flag(cpu::FLAG_Z));
    println!("✅ DEX");
}

fn test_iny() {
    let mut cpu = make_cpu();
    cpu.y = 0xFF;
    cpu.write_byte(0x0400, 0xC8); // INY
    run(&mut cpu);
    assert_eq!(cpu.y, 0x00);
    assert!(cpu.get_flag(cpu::FLAG_Z));
    println!("✅ INY (wrap)");
}

fn test_dey() {
    let mut cpu = make_cpu();
    cpu.y = 0x00;
    cpu.write_byte(0x0400, 0x88); // DEY
    run(&mut cpu);
    assert_eq!(cpu.y, 0xFF);
    assert!(cpu.get_flag(cpu::FLAG_N));
    println!("✅ DEY (wrap)");
}

fn test_inc_memory() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x0010, 0x41);
    cpu.write_byte(0x0400, 0xE6); // INC $10
    cpu.write_byte(0x0401, 0x10);
    run(&mut cpu);
    assert_eq!(cpu.read_byte(0x0010), 0x42);
    println!("✅ INC memory");
}

fn test_dec_memory() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x0010, 0x01);
    cpu.write_byte(0x0400, 0xC6); // DEC $10
    cpu.write_byte(0x0401, 0x10);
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
    cpu.write_byte(0x0400, 0x09); // ORA #$0F
    cpu.write_byte(0x0401, 0x0F);
    run(&mut cpu);
    assert_eq!(cpu.a, 0xAF);
    assert!(cpu.get_flag(cpu::FLAG_N));
    println!("✅ ORA");
}

fn test_and() {
    let mut cpu = make_cpu();
    cpu.a = 0b1111_0000;
    cpu.write_byte(0x0400, 0x29); // AND #$0F
    cpu.write_byte(0x0401, 0x0F);
    run(&mut cpu);
    assert_eq!(cpu.a, 0x00);
    assert!(cpu.get_flag(cpu::FLAG_Z));
    println!("✅ AND (result zero)");
}

fn test_eor() {
    let mut cpu = make_cpu();
    cpu.a = 0xFF;
    cpu.write_byte(0x0400, 0x49); // EOR #$FF
    cpu.write_byte(0x0401, 0xFF);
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
    cpu.write_byte(0x0400, 0x0A); // ASL A
    run(&mut cpu);
    assert_eq!(cpu.a, 0b0000_0010);
    assert!(cpu.get_flag(cpu::FLAG_C)); // bit7 移出 = 1
    println!("✅ ASL accumulator");
}

fn test_lsr_accumulator() {
    let mut cpu = make_cpu();
    cpu.a = 0b0000_0011;
    cpu.write_byte(0x0400, 0x4A); // LSR A
    run(&mut cpu);
    assert_eq!(cpu.a, 0b0000_0001);
    assert!(cpu.get_flag(cpu::FLAG_C)); // bit0 移出 = 1
    println!("✅ LSR accumulator");
}

fn test_rol() {
    let mut cpu = make_cpu();
    cpu.a = 0b1000_0000;
    cpu.set_flag(cpu::FLAG_C, true);
    cpu.write_byte(0x0400, 0x2A); // ROL A
    run(&mut cpu);
    assert_eq!(cpu.a, 0b0000_0001);
    assert!(cpu.get_flag(cpu::FLAG_C)); // old bit7 → C
    println!("✅ ROL");
}

fn test_ror() {
    let mut cpu = make_cpu();
    cpu.a = 0b0000_0001;
    cpu.set_flag(cpu::FLAG_C, true);
    cpu.write_byte(0x0400, 0x6A); // ROR A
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
    cpu.write_byte(0x0400, 0x4C); // JMP $0500
    cpu.write_byte(0x0401, 0x00);
    cpu.write_byte(0x0402, 0x05);
    run(&mut cpu);
    assert_eq!(cpu.pc, 0x0500);
    println!("✅ JMP absolute");
}

fn test_jsr_rts() {
    let mut cpu = make_cpu();
    cpu.sp = 0xFD;
    cpu.write_byte(0x0400, 0x20); // JSR $0500
    cpu.write_byte(0x0401, 0x00);
    cpu.write_byte(0x0402, 0x05);
    // 在 $0500 处放 RTS
    cpu.write_byte(0x0500, 0x60); // RTS
    run(&mut cpu); // 执行 JSR
    assert_eq!(cpu.pc, 0x0500); // 跳到了 $0500
    run(&mut cpu); // 执行 RTS
    assert_eq!(cpu.pc, 0x0403); // 回到 JSR 后面
    println!("✅ JSR + RTS");
}

fn test_beq_taken() {
    let mut cpu = make_cpu();
    cpu.set_flag(cpu::FLAG_Z, true);
    cpu.write_byte(0x0400, 0xF0); // BEQ +5
    cpu.write_byte(0x0401, 0x05);
    run(&mut cpu);
    assert_eq!(cpu.pc, 0x0407); // 8000 + 2 + 5 = 8007
    println!("✅ BEQ (taken)");
}

fn test_beq_not_taken() {
    let mut cpu = make_cpu();
    cpu.set_flag(cpu::FLAG_Z, false);
    cpu.write_byte(0x0400, 0xF0); // BEQ +5
    cpu.write_byte(0x0401, 0x05);
    run(&mut cpu);
    assert_eq!(cpu.pc, 0x0402); // 不跳转，跳过两个字节
    println!("✅ BEQ (not taken)");
}

fn test_bne() {
    let mut cpu = make_cpu();
    cpu.set_flag(cpu::FLAG_Z, false);
    cpu.write_byte(0x0400, 0xD0); // BNE -3 (向后跳)
    cpu.write_byte(0x0401, 0xFD); // -3 = $FD
    run(&mut cpu);
    assert_eq!(cpu.pc, 0x03FF); // 8000 + 2 - 3 = 7FFF
    println!("✅ BNE backward branch");
}

fn test_bcc() {
    let mut cpu = make_cpu();
    cpu.set_flag(cpu::FLAG_C, false);
    cpu.write_byte(0x0400, 0x90); // BCC +3
    cpu.write_byte(0x0401, 0x03);
    run(&mut cpu);
    assert_eq!(cpu.pc, 0x0405);
    println!("✅ BCC (taken)");
}

fn test_bcs() {
    let mut cpu = make_cpu();
    cpu.set_flag(cpu::FLAG_C, true);
    cpu.write_byte(0x0400, 0xB0); // BCS +3
    cpu.write_byte(0x0401, 0x03);
    run(&mut cpu);
    assert_eq!(cpu.pc, 0x0405);
    println!("✅ BCS (taken)");
}

// ============================================================
// 栈
// ============================================================
fn test_pha_pla() {
    let mut cpu = make_cpu();
    cpu.a = 0x42;
    cpu.sp = 0xFD;
    cpu.write_byte(0x0400, 0x48); // PHA
    run(&mut cpu);
    assert_eq!(cpu.read_byte(0x01FD), 0x42); // 栈顶是 $42
    // 现在 PLA
    cpu.write_byte(0x0401, 0x68); // PLA
    cpu.a = 0x00;
    run(&mut cpu);
    assert_eq!(cpu.a, 0x42);
    println!("✅ PHA + PLA");
}

fn test_php_plp() {
    let mut cpu = make_cpu();
    cpu.status = 0b1010_0101; // 随意设一些标志
    cpu.write_byte(0x0400, 0x08); // PHP
    run(&mut cpu);
    // PHP 压入时 B=1, U=1
    let pushed = cpu.read_byte(0x01FD);
    assert_eq!(pushed, 0b1010_0101 | cpu::FLAG_B | cpu::FLAG_U);
    // PLP
    cpu.write_byte(0x0401, 0x28); // PLP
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
    cpu.write_byte(0x0400, 0x38); // SEC
    run(&mut cpu);
    assert!(cpu.get_flag(cpu::FLAG_C));
    cpu.write_byte(0x0401, 0x18); // CLC
    run(&mut cpu);
    assert!(!cpu.get_flag(cpu::FLAG_C));
    println!("✅ SEC + CLC");
}

fn test_sei_cli() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x0400, 0x78); // SEI
    run(&mut cpu);
    assert!(cpu.get_flag(cpu::FLAG_I));
    cpu.write_byte(0x0401, 0x58); // CLI
    run(&mut cpu);
    assert!(!cpu.get_flag(cpu::FLAG_I));
    println!("✅ SEI + CLI");
}

fn test_sed_cld() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x0400, 0xF8); // SED
    run(&mut cpu);
    assert!(cpu.get_flag(cpu::FLAG_D));
    cpu.write_byte(0x0401, 0xD8); // CLD
    run(&mut cpu);
    assert!(!cpu.get_flag(cpu::FLAG_D));
    println!("✅ SED + CLD");
}

fn test_clv() {
    let mut cpu = make_cpu();
    cpu.set_flag(cpu::FLAG_V, true);
    cpu.write_byte(0x0400, 0xB8); // CLV
    run(&mut cpu);
    assert!(!cpu.get_flag(cpu::FLAG_V));
    println!("✅ CLV");
}

fn test_bit() {
    let mut cpu = make_cpu();
    cpu.a = 0xFF; // 确保 AND 结果非零
    cpu.write_byte(0x0010, 0xC0); // bit6=1, bit7=1
    cpu.write_byte(0x0400, 0x24); // BIT $10
    cpu.write_byte(0x0401, 0x10);
    run(&mut cpu);
    assert!(!cpu.get_flag(cpu::FLAG_Z)); // 0xFF & 0xC0 = 0xC0 ≠ 0 → Z=0
    assert!(cpu.get_flag(cpu::FLAG_V));
    assert!(cpu.get_flag(cpu::FLAG_N));
    println!("✅ BIT");
}

fn test_nop() {
    let mut cpu = make_cpu();
    cpu.write_byte(0x0400, 0xEA); // NOP
    run(&mut cpu);
    assert_eq!(cpu.pc, 0x0401);
    assert_eq!(cpu.cycles, 2);
    println!("✅ NOP");
}

// ============================================================
// 图块渲染测试 — 用 ASCII 艺术验证 render_tile
// ============================================================
fn run_tile_render_test() {
    println!("\n=== 图块渲染测试 ===\n");

    // 加载 nestest 的 CHR ROM
    let rom = match rom::Rom::load("ROMs/nestest.nes") {
        Ok(r) => r,
        Err(e) => {
            println!("❌ 加载失败: {}", e);
            return;
        }
    };

    let mut ppu = ppu::Ppu::new();
    ppu.load_chr_rom(rom.chr_rom.clone());
    println!("CHR ROM 大小: {} 字节", ppu.chr_rom.len());

    // dump tile $30 的原始 16 字节，检查是否有数据
    let off = 0x30 * 16;
    print!("Tile $30 原始字节: ");
    for i in 0..16 {
        print!("{:02X} ", ppu.chr_rom[off + i]);
    }
    println!();
    print!("Tile $30 plane0: ");
    for i in 0..8 { print!("{:08b} ", ppu.chr_rom[off + i]); }
    println!();
    print!("Tile $30 plane1: ");
    for i in 0..8 { print!("{:08b} ", ppu.chr_rom[off + 8 + i]); }
    println!();

    // 设置一个简单的调色板：
    //   $3F00=黑(0F), $3F01=白(20), $3F02=红(16), $3F03=蓝(02)
    // 这样 color_index 0=黑, 1=白, 2=红, 3=蓝
    ppu.palette[0x00] = 0x0F; // 黑
    ppu.palette[0x01] = 0x20; // 白
    ppu.palette[0x02] = 0x16; // 红
    ppu.palette[0x03] = 0x02; // 蓝

    // 渲染几个 tile 看看。nestest 的 CHR 里 tile 0x30 应该是 '0'
    // 我们用第 0 组调色板（palette_group=0）
    for tile_id in [0x30u8, 0x31u8, 0x32u8].iter() {
        println!("--- Tile ${:02X} ---", tile_id);
        let pixels = ppu.render_tile(*tile_id, 0);

        // 用 ASCII 画出来：非黑色就画 ■，黑色画空格
        for y in 0..8 {
            let mut line = String::new();
            for x in 0..8 {
                let [r, g, b] = pixels[y * 8 + x];
                // 黑色(0x0F=[0,0,0]) 画空格，其他画 ■
                if r == 0 && g == 0 && b == 0 {
                    line.push(' ');
                } else {
                    line.push('■');
                }
            }
            println!("│{}│", line);
        }
        println!();
    }
}

// ============================================================
// 背景渲染测试 — 手动填充 Name Table 看效果
// ============================================================
fn run_background_render_test() {
    println!("\n=== 背景渲染测试 ===\n");

    let rom = match rom::Rom::load("ROMs/nestest.nes") {
        Ok(r) => r,
        Err(e) => {
            println!("❌ 加载失败: {}", e);
            return;
        }
    };

    let mut ppu = ppu::Ppu::new();
    ppu.load_chr_rom(rom.chr_rom.clone());

    // 调色板：0=黑, 1=白, 2=红, 3=蓝
    ppu.palette[0x00] = 0x0F;
    ppu.palette[0x01] = 0x20;
    ppu.palette[0x02] = 0x16;
    ppu.palette[0x03] = 0x02;

    // 手动把 Name Table $2000 填满 tile 编号
    // nestest 的 CHR 里 $30='0', $31='1', $32='2'...
    // 我们填一个棋盘模式：偶数格放 '0'，奇数格放 '1'
    for row in 0..30 {
        for col in 0..32 {
            let tile = if (row + col) % 2 == 0 { 0x30 } else { 0x31 };
            let addr = 0x2000 + row * 32 + col;
            // 直接写 vram（注意要经过镜像映射）
            let mapped = ppu.mirror_nametable_public(addr) as usize;
            ppu.vram[mapped] = tile;
        }
    }

    // 调试：dump vram 前 64 字节看看写进去没
    print!("vram[0..32]: ");
    for i in 0..32 {
        print!("{:02X} ", ppu.vram[i]);
    }
    println!();
    print!("mirror($2000) = {}, ", ppu.mirror_nametable_public(0x2000));
    println!("mirror($2020) = {}", ppu.mirror_nametable_public(0x2020));

    // 渲染
    let fb = ppu.render_background(0x2000);

    // 调试：检查 framebuffer 第一个非黑像素
    let mut found = 0;
    for (i, p) in fb.iter().enumerate() {
        if p[0] != 0 || p[1] != 0 || p[2] != 0 {
            if found < 3 {
                println!("fb[{}] = ({},{},{})  (x={},y={})", i, p[0], p[1], p[2], i%256, i/256);
            }
            found += 1;
        }
    }
    println!("非黑像素总数: {}", found);

    // 用 ASCII 画出来（缩放显示：采样每个 tile 的中心像素）
    println!("背景渲染结果（棋盘 0/1）：");
    for y in (0..240).step_by(8) {
        let mut line = String::new();
        for x in (0..256).step_by(8) {
            // 采样 tile 中心 (x+4, y+4)，避开左上角的空白边框
            let [r, g, b] = fb[(y + 4) * 256 + (x + 4)];
            if r == 0 && g == 0 && b == 0 {
                line.push(' ');
            } else {
                line.push('■');
            }
        }
        println!("{}", line);
    }
}

// ============================================================
// 图形窗口 — 用 minifb 显示背景
// ============================================================
fn run_window() {
    use minifb::{Key, Window, WindowOptions};

    // 1. 加载真实 ROM，创建 CPU 并复位
    let rom = rom::Rom::load("ROMs/mario.nes").expect("无法加载 mario.nes");
    let mut cpu = cpu::Cpu::new();
    cpu.bus.load_rom(rom);
    cpu.reset(); // 从 $FFFC/$FFFD 读复位向量
    println!("CPU 复位，PC = ${:04X}", cpu.pc);

    // 2. 创建窗口
    let mut window = Window::new(
        "NES Emulator — Mario",
        256, 240,
        WindowOptions::default(),
    ).expect("无法创建窗口");
    window.set_target_fps(60);
    println!("窗口已打开，按 ESC 或关闭窗口退出");

    // 3. 像素缓冲区（minifb 需要 u32 格式）
    let mut buffer: Vec<u32> = vec![0; 256 * 240];

    // 4. 主循环
    while window.is_open() && !window.is_key_down(Key::Escape) {
        let mut frame_complete = false;

        // 一直执行 CPU 指令，直到一帧画完
        while !frame_complete {
            // 4a. CPU 跑一条指令
            let cpu_cycles = cpu.step() as u16;

            // 4b. PPU 推进 3 倍周期
            for _ in 0..(cpu_cycles * 3) {
                let ppu_result = cpu.bus.ppu.step();
                if ppu_result.nmi {
                    cpu.nmi();
                }
                if ppu_result.frame_complete {
                    frame_complete = true;
                }
            }
        }

        // 5. 读取键盘状态，更新手柄
        //    NES 手柄按键位掩码: bit0=A bit1=B bit2=Select bit3=Start
        //                         bit4=上 bit5=下 bit6=左 bit7=右
        cpu.bus.joypad1_state = 0;
        if window.is_key_down(Key::Z)         { cpu.bus.joypad1_state |= bus::JOYPAD_A; }
        if window.is_key_down(Key::X)         { cpu.bus.joypad1_state |= bus::JOYPAD_B; }
        if window.is_key_down(Key::Enter)     { cpu.bus.joypad1_state |= bus::JOYPAD_START; }
        if window.is_key_down(Key::LeftShift) { cpu.bus.joypad1_state |= bus::JOYPAD_SELECT; }
        if window.is_key_down(Key::Up)        { cpu.bus.joypad1_state |= bus::JOYPAD_UP; }
        if window.is_key_down(Key::Down)      { cpu.bus.joypad1_state |= bus::JOYPAD_DOWN; }
        if window.is_key_down(Key::Left)      { cpu.bus.joypad1_state |= bus::JOYPAD_LEFT; }
        if window.is_key_down(Key::Right)     { cpu.bus.joypad1_state |= bus::JOYPAD_RIGHT; }

        // 6. 一帧完成，渲染背景 + 精灵
        //    背景 Pattern Table 选择：ctrl bit4=0 用 $0000 表，=1 用 $1000 表
        let bg_pattern_table = if cpu.bus.ppu.ctrl & 0b0001_0000 != 0 { 0x1000 } else { 0x0000 };
        let (mut rgb_pixels, bg_opaque) =
            cpu.bus.ppu.render_background_with_opaque(0x2000, bg_pattern_table);
        let sprite_height = if cpu.bus.ppu.ctrl & 0b0010_0000 != 0 { 16 } else { 8 };
        cpu.bus.ppu.render_sprites(&mut rgb_pixels, sprite_height);

        // 6.5 检测 sprite 0 hit
        if cpu.bus.ppu.check_sprite0_hit(&bg_opaque) {
            cpu.bus.ppu.status |= 0b0100_0000; // STATUS_SPRITE0
        }

        // 7. 转 u32 并贴到窗口
        for (i, [r, g, b]) in rgb_pixels.iter().enumerate() {
            buffer[i] = (*r as u32) << 16 | (*g as u32) << 8 | *b as u32;
        }
        window
            .update_with_buffer(&buffer, 256, 240)
            .expect("更新窗口失败");
    }

    println!("窗口已关闭");
}

// ============================================================
// 无窗口诊断 — 快速跑 N 帧，看 CPU/PPU 是否卡死
// ============================================================
fn run_diagnostic() {
    let rom = rom::Rom::load("ROMs/mario.nes").expect("无法加载 mario.nes");
    let mut cpu = cpu::Cpu::new();
    cpu.bus.load_rom(rom);
    cpu.reset();
    println!("CPU 复位，PC = ${:04X}", cpu.pc);

    for frame in 1..=1000 {
        let mut frame_complete = false;
        while !frame_complete {
            let cpu_cycles = cpu.step() as u16;
            for _ in 0..(cpu_cycles * 3) {
                let r = cpu.bus.ppu.step();
                if r.nmi {
                    cpu.nmi();
                }
                if r.frame_complete {
                    frame_complete = true;
                }
            }
        }

        // 渲染背景并检测 sprite 0 hit
        let bg_pt = if cpu.bus.ppu.ctrl & 0b0001_0000 != 0 { 0x1000 } else { 0x0000 };
        let (_rgb, bg_opaque) = cpu.bus.ppu.render_background_with_opaque(0x2000, bg_pt);
        if cpu.bus.ppu.check_sprite0_hit(&bg_opaque) {
            cpu.bus.ppu.status |= 0b0100_0000;
        }

        // 每帧打印一次 PC
        if frame <= 30 || frame % 100 == 0 {
            let s0y = cpu.bus.ppu.oam[0];
            let s0t = cpu.bus.ppu.oam[1];
            let s0x = cpu.bus.ppu.oam[3];
            let sprite0_bit = cpu.bus.ppu.status & 0x40 != 0;
            println!(
                "F{:>3} PC=${:04X} s0=[Y=${:02X} tile=${:02X} X=${:02X}] status=${:02X} hit={}",
                frame, cpu.pc, s0y, s0t, s0x, cpu.bus.ppu.status, sprite0_bit
            );
        }
    }
}
