// iNES 格式 ROM 解析器
// 文档参考: https://www.nesdev.org/wiki/INES
use std::fs;

pub struct Rom {
    pub prg_rom: Vec<u8>, // PRG ROM 数据（CPU 执行的代码）
    pub chr_rom: Vec<u8>, // CHR ROM 数据（PPU 用的图块）
    pub mapper: u8,       // 映射器编号
    pub mirroring: Mirroring,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Mirroring {
    Vertical,
    Horizontal,
}

impl Rom {
    pub fn load(path: &str) -> Result<Self, String> {
        // 1. 读取整个文件为字节
        let bytes = fs::read(path).map_err(|e| e.to_string())?;

        // 2. 验证魔术字 "NES\x1A"
        if bytes.len() < 16 || &bytes[0..4] != b"NES\x1A" {
            return Err("不是合法的 iNES 文件".to_string());
        }

        // 3. 解析 header
        let prg_kb = bytes[4] as usize;
        let chr_kb = bytes[5] as usize;
        let flag6 = bytes[6];
        let flag7 = bytes[7];

        //    PRG/CHR 大小（PRG 单位 16KB，CHR 单位 8KB）
        let prg_size = prg_kb * 16384;
        let chr_size = chr_kb * 8192;

        //    镜像模式：flag6 bit0（0=水平，1=垂直）
        let mirroring = if flag6 & 0b0000_0001 == 0 {
            Mirroring::Horizontal
        } else {
            Mirroring::Vertical
        };

        //    Trainer：flag6 bit2 为 1 时，header 后有 512 字节 trainer
        let trainer_size = if flag6 & 0b0000_0100 != 0 { 512 } else { 0 };

        //    映射器编号：flag7 高 4 位 + flag6 高 4 位
        let mapper = (flag7 & 0xF0) | (flag6 >> 4);

        // 4. 切出各段数据
        let prg_start = 16 + trainer_size;
        let prg_rom = bytes[prg_start..prg_start + prg_size].to_vec();

        // CHR ROM 可能是 0（表示用 CHR RAM，没有图块数据）
        let chr_rom = if chr_size > 0 {
            bytes[prg_start + prg_size..prg_start + prg_size + chr_size].to_vec()
        } else {
            Vec::new()
        };

        Ok(Rom {
            prg_rom,
            chr_rom,
            mapper,
            mirroring,
        })
    }
}
