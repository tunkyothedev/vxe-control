//! CompX (0x3554 / 0x373B) protocol definitions, packet codecs, and EEPROM config model
//! for VXE Dragonfly R1 SE Plus.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Primary vendor ID used by VXE / CompX devices.
pub const VXE_VID: u16 = 0x3554;
/// Wired USB-C PID for VXE Dragonfly R1 SE Plus.
pub const VXE_R1_SE_PLUS_WIRED_PID: u16 = 0xF58F;
/// Wireless 2.4GHz stock dongle PID for VXE Dragonfly R1 SE Plus.
pub const VXE_R1_SE_PLUS_WIRELESS_PID: u16 = 0xF58E;

/// 1K wireless dongle VID/PID observed on VXE R1 SE Plus hardware.
pub const ALT_WIRELESS_VID: u16 = 0x373B;
pub const ALT_WIRELESS_PID: u16 = 0x1085;

/// HID vendor control interface selection criteria.
pub const CONTROL_USAGE_PAGE: u16 = 0xFF02;
pub const CONTROL_USAGE: u16 = 0x0002;

/// Fixed CompX HID report framing constants.
pub const REPORT_ID_CONTROL: u8 = 0x08;
pub const REPORT_ID_RESPONSE_ALT: u8 = 0x09;
pub const PACKET_LEN: usize = 17;
pub const PAYLOAD_DATA_OFFSET: usize = 6;
pub const MAX_DATA_LEN: usize = 10;
pub const CHECKSUM_INDEX: usize = 16;
pub const CHECKSUM_TARGET: u8 = 0x55;

/// Safe editable EEPROM range for v1 configuration fields.
pub const CONFIG_EEPROM_MIN: u16 = 0x00;
pub const CONFIG_EEPROM_MAX: u16 = 0xBC;
pub const EEPROM_SNAPSHOT_LEN: usize = 0xC0;

/// DPI hardware constraints for VXE R1 SE Plus (PAW3395SE).
pub const DPI_MIN: u16 = 50;
pub const DPI_MAX: u16 = 18_000;
pub const DPI_STEP: u16 = 50;
pub const DPI_STAGE_SLOTS: usize = 8;

/// Known CompX EEPROM addresses.
pub mod addr {
    pub const POLLING_RATE: u16 = 0x00;
    pub const DPI_STAGE_COUNT: u16 = 0x02;
    pub const DPI_ACTIVE_INDEX: u16 = 0x04;
    pub const LOD: u16 = 0x0A;
    pub const DPI_TABLE: u16 = 0x0C;
    pub const DPI_COLORS: u16 = 0x2C;
    pub const DEBOUNCE_MS: u16 = 0xA9;
    pub const MOTION_SYNC: u16 = 0xAB;
    pub const SLEEP_TIMEOUT_A: u16 = 0xAD;
    pub const ANGLE_SNAPPING: u16 = 0xAF;
    pub const RIPPLE_CONTROL: u16 = 0xB1;
    pub const SLEEP_TIMEOUT_B: u16 = 0xB7;
    pub const SENSOR_MODE: u16 = 0xB9;
}

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("unsupported packet length: expected {expected}, got {actual}")]
    InvalidLength { expected: usize, actual: usize },
    #[error("unexpected report ID: 0x{0:02X}")]
    UnexpectedReportId(u8),
    #[error("checksum mismatch: expected 0x{expected:02X}, got 0x{actual:02X}")]
    ChecksumMismatch { expected: u8, actual: u8 },
    #[error("invalid data length {0} (max {MAX_DATA_LEN})")]
    InvalidDataLength(usize),
    #[error("refusing EEPROM write outside safe config range 0x{CONFIG_EEPROM_MIN:02X}..=0x{CONFIG_EEPROM_MAX:02X}: 0x{addr:04X} (len {len})")]
    UnsafeEepromAddress { addr: u16, len: usize },
    #[error("unexpected command ID: expected 0x{expected:02X}, got 0x{actual:02X}")]
    UnexpectedCommand { expected: u8, actual: u8 },
    #[error("invalid config value: {0}")]
    InvalidConfigValue(String),
    #[error("device reported error status: 0x{0:02X}")]
    DeviceError(u8),
}

/// CompX command IDs (Report ID 0x08, Byte 1).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandId {
    GetWirelessMouseOnline = 0x03,
    GetBatteryLevel = 0x04,
    SetEeprom = 0x07,
    GetEeprom = 0x08,
    GetCurrentConfig = 0x0E,
    GetMouseCidMid = 0x10,
    GetMouseVersion = 0x12,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionMode {
    Wired,
    Wireless24Ghz,
    Disconnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryStatus {
    pub level_percent: u8,
    pub wired: bool,
    pub charging: bool,
    pub voltage_mv: Option<u16>,
    pub online: Option<bool>,
    pub sleeping: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PollingRate {
    Hz125 = 125,
    Hz250 = 250,
    Hz500 = 500,
    Hz1000 = 1000,
}

impl PollingRate {
    /// Decodes the CompX EEPROM polling-rate mask (`rate = 1000 / mask`).
    pub fn from_mask(mask: u8) -> Option<Self> {
        match mask {
            0x08 => Some(Self::Hz125),
            0x04 => Some(Self::Hz250),
            0x02 => Some(Self::Hz500),
            0x01 => Some(Self::Hz1000),
            _ => None,
        }
    }

    pub fn to_mask(self) -> u8 {
        match self {
            Self::Hz125 => 0x08,
            Self::Hz250 => 0x04,
            Self::Hz500 => 0x02,
            Self::Hz1000 => 0x01,
        }
    }

    pub fn from_hz(hz: u16) -> Option<Self> {
        match hz {
            125 => Some(Self::Hz125),
            250 => Some(Self::Hz250),
            500 => Some(Self::Hz500),
            1000 => Some(Self::Hz1000),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpiStage {
    pub index: u8,
    pub enabled: bool,
    pub dpi: u16,
    pub color_rgb: [u8; 3],
    pub checksum_valid: bool,
    pub color_checksum_valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseConfig {
    pub polling_rate: PollingRate,
    pub max_dpi_stages: u8,
    pub active_dpi_stage: u8,
    pub dpi_stages: Vec<DpiStage>,
    pub lod_mm: u8,
    pub debounce_ms: u8,
    pub motion_sync: bool,
    pub angle_snapping: bool,
    pub ripple_control: bool,
    pub sensor_high_performance: bool,
    pub sleep_timeout_seconds: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EepromRegion {
    pub addr: u16,
    pub data: Vec<u8>,
}

/// Computes the CompX checksum byte so that the modulo-256 sum of all 17 bytes equals `0x55`.
pub fn compute_checksum(packet_without_checksum: &[u8; 16]) -> u8 {
    let sum: u8 = packet_without_checksum
        .iter()
        .fold(0u8, |acc, &b| acc.wrapping_add(b));
    CHECKSUM_TARGET.wrapping_sub(sum)
}

/// Validates a 17-byte CompX packet's report ID and `0x55` modulo-256 checksum.
pub fn validate_packet(raw: &[u8]) -> Result<[u8; PACKET_LEN], ProtocolError> {
    if raw.len() < PACKET_LEN {
        return Err(ProtocolError::InvalidLength {
            expected: PACKET_LEN,
            actual: raw.len(),
        });
    }
    let pkt: [u8; PACKET_LEN] = raw[..PACKET_LEN].try_into().unwrap();
    if pkt[0] != REPORT_ID_CONTROL && pkt[0] != REPORT_ID_RESPONSE_ALT {
        return Err(ProtocolError::UnexpectedReportId(pkt[0]));
    }
    let expected = compute_checksum(pkt[..16].try_into().unwrap());
    if pkt[CHECKSUM_INDEX] != expected {
        return Err(ProtocolError::ChecksumMismatch {
            expected,
            actual: pkt[CHECKSUM_INDEX],
        });
    }
    Ok(pkt)
}

/// Builds a 17-byte read-only CompX command packet.
pub fn build_read_command(
    cmd: CommandId,
    address: u16,
    read_len: u8,
) -> Result<[u8; PACKET_LEN], ProtocolError> {
    if usize::from(read_len) > MAX_DATA_LEN {
        return Err(ProtocolError::InvalidDataLength(usize::from(read_len)));
    }
    let mut prefix = [0u8; 16];
    prefix[0] = REPORT_ID_CONTROL;
    prefix[1] = cmd as u8;
    prefix[2] = 0x00;
    let addr_bytes = address.to_be_bytes();
    prefix[3] = addr_bytes[0];
    prefix[4] = addr_bytes[1];
    prefix[5] = read_len;

    let mut pkt = [0u8; PACKET_LEN];
    pkt[..16].copy_from_slice(&prefix);
    pkt[CHECKSUM_INDEX] = compute_checksum(&prefix);
    Ok(pkt)
}

/// Builds a 17-byte EEPROM write command (`0x07` opcode) within the safe config range.
pub fn build_eeprom_write_request(
    address: u16,
    data: &[u8],
) -> Result<[u8; PACKET_LEN], ProtocolError> {
    if data.is_empty() || data.len() > MAX_DATA_LEN {
        return Err(ProtocolError::InvalidDataLength(data.len()));
    }
    let end = address.saturating_add((data.len() - 1) as u16);
    if address < CONFIG_EEPROM_MIN || end > CONFIG_EEPROM_MAX {
        return Err(ProtocolError::UnsafeEepromAddress {
            addr: address,
            len: data.len(),
        });
    }

    let mut prefix = [0u8; 16];
    prefix[0] = REPORT_ID_CONTROL;
    prefix[1] = CommandId::SetEeprom as u8;
    prefix[2] = 0x00;
    let addr_bytes = address.to_be_bytes();
    prefix[3] = addr_bytes[0];
    prefix[4] = addr_bytes[1];
    prefix[5] = data.len() as u8;
    prefix[PAYLOAD_DATA_OFFSET..PAYLOAD_DATA_OFFSET + data.len()].copy_from_slice(data);

    let mut pkt = [0u8; PACKET_LEN];
    pkt[..16].copy_from_slice(&prefix);
    pkt[CHECKSUM_INDEX] = compute_checksum(&prefix);
    Ok(pkt)
}

/// Builds the 17-byte battery query packet (`08 04 ... 49`).
pub fn build_battery_request() -> [u8; PACKET_LEN] {
    build_read_command(CommandId::GetBatteryLevel, 0, 0).expect("valid static packet")
}

/// Builds the 17-byte wireless link-state query packet (`08 03 ... 4A`).
pub fn build_online_request() -> [u8; PACKET_LEN] {
    build_read_command(CommandId::GetWirelessMouseOnline, 0, 0).expect("valid static packet")
}

/// Builds a 17-byte EEPROM read request (`0x08` opcode) for up to 10 bytes.
pub fn build_eeprom_read_request(address: u16, len: u8) -> Result<[u8; PACKET_LEN], ProtocolError> {
    build_read_command(CommandId::GetEeprom, address, len)
}

/// Parses a validated 17-byte battery response (`0x04`).
pub fn parse_battery_response(raw: &[u8]) -> Result<BatteryStatus, ProtocolError> {
    let pkt = validate_packet(raw)?;
    if pkt[1] != CommandId::GetBatteryLevel as u8 {
        return Err(ProtocolError::UnexpectedCommand {
            expected: CommandId::GetBatteryLevel as u8,
            actual: pkt[1],
        });
    }
    let level_percent = pkt[6];
    let wired = pkt[7] != 0;
    let raw_voltage = u16::from_be_bytes([pkt[8], pkt[9]]);
    let voltage_mv = (raw_voltage > 0).then_some(raw_voltage);

    Ok(BatteryStatus {
        level_percent,
        wired,
        charging: wired && level_percent < 100,
        voltage_mv,
        online: None,
        sleeping: false,
    })
}

/// Parses a validated 17-byte wireless link-state response (`0x03`).
pub fn parse_online_response(raw: &[u8]) -> Result<bool, ProtocolError> {
    let pkt = validate_packet(raw)?;
    if pkt[1] != CommandId::GetWirelessMouseOnline as u8 {
        return Err(ProtocolError::UnexpectedCommand {
            expected: CommandId::GetWirelessMouseOnline as u8,
            actual: pkt[1],
        });
    }
    Ok(pkt[6] != 0)
}

/// Parses a validated 17-byte EEPROM read response (`0x08`) and returns `(address, data_slice)`.
pub fn parse_eeprom_read_response(raw: &[u8]) -> Result<(u16, Vec<u8>), ProtocolError> {
    let pkt = validate_packet(raw)?;
    if pkt[1] != CommandId::GetEeprom as u8 {
        return Err(ProtocolError::UnexpectedCommand {
            expected: CommandId::GetEeprom as u8,
            actual: pkt[1],
        });
    }
    let address = u16::from_be_bytes([pkt[3], pkt[4]]);
    let data_len = usize::from(pkt[5]);
    if data_len > MAX_DATA_LEN {
        return Err(ProtocolError::InvalidDataLength(data_len));
    }
    Ok((
        address,
        pkt[PAYLOAD_DATA_OFFSET..PAYLOAD_DATA_OFFSET + data_len].to_vec(),
    ))
}

/// Validates a 2-byte `(value, crc)` pair stored in CompX EEPROM (`value + crc == 0x55 mod 256`).
pub fn check_pair_checksum(value: u8, crc: u8) -> bool {
    value.wrapping_add(crc) == CHECKSUM_TARGET
}

/// Encodes a 2-byte `(value, crc)` pair for CompX EEPROM.
pub fn encode_pair(value: u8) -> [u8; 2] {
    [value, CHECKSUM_TARGET.wrapping_sub(value)]
}

/// Validates a 4-byte record `[b0, b1, b2, crc]` stored in CompX EEPROM (`sum == 0x55 mod 256`).
pub fn check_record4_checksum(rec: [u8; 4]) -> bool {
    rec[0]
        .wrapping_add(rec[1])
        .wrapping_add(rec[2])
        .wrapping_add(rec[3])
        == CHECKSUM_TARGET
}

/// Encodes a 4-byte record `[b0, b1, b2, crc]` for CompX EEPROM.
pub fn encode_record4(b0: u8, b1: u8, b2: u8) -> [u8; 4] {
    let sum = b0.wrapping_add(b1).wrapping_add(b2);
    [b0, b1, b2, CHECKSUM_TARGET.wrapping_sub(sum)]
}

/// Snaps a DPI value to valid VXE R1 SE Plus bounds (`50..=18000` in steps of `50`).
pub fn snap_dpi(dpi: u16) -> u16 {
    let clamped = dpi.clamp(DPI_MIN, DPI_MAX);
    ((clamped + DPI_STEP / 2) / DPI_STEP * DPI_STEP).clamp(DPI_MIN, DPI_MAX)
}

/// Encodes a symmetric X/Y DPI stage into `[code_x, code_y, flags, crc]`.
pub fn encode_dpi_record(dpi: u16) -> [u8; 4] {
    let snapped = snap_dpi(dpi);
    let code = (snapped / DPI_STEP) - 1;
    let hi = ((code >> 8) as u8) & 0x03;
    let lo = code as u8;
    let flags = (hi << 6) | (hi << 2);
    encode_record4(lo, lo, flags)
}

/// Decodes a 4-byte DPI record `[code_x, code_y, flags, crc]`.
pub fn decode_dpi_record(rec: [u8; 4]) -> Option<(u16, bool)> {
    let valid = check_record4_checksum(rec);
    if !valid || rec == [0xFF; 4] {
        return None;
    }
    let flags = rec[2];
    let code = u32::from(rec[0]) | (u32::from(flags >> 6) << 8);
    let base = if flags & 0x22 != 0 { 100 } else { 50 };
    let mut dpi = (code + 1) * base;
    if flags & 0x11 != 0 {
        dpi *= 2;
    }
    u16::try_from(dpi)
        .ok()
        .filter(|&v| (DPI_MIN..=30_000).contains(&v))
        .map(|v| (v, true))
}

/// Encodes an RGB LED color into `[r, g, b, crc]`.
pub fn encode_color_record(rgb: [u8; 3]) -> [u8; 4] {
    encode_record4(rgb[0], rgb[1], rgb[2])
}

impl MouseConfig {
    /// Decodes a CompX EEPROM snapshot (`0x00..0xC0`, min `0xBA` bytes).
    pub fn from_eeprom_snapshot(eeprom: &[u8]) -> Result<Self, ProtocolError> {
        const MIN_LEN: usize = 0xBA;
        if eeprom.len() < MIN_LEN {
            return Err(ProtocolError::InvalidLength {
                expected: MIN_LEN,
                actual: eeprom.len(),
            });
        }

        let polling_rate = PollingRate::from_mask(eeprom[addr::POLLING_RATE as usize])
            .unwrap_or(PollingRate::Hz1000);
        let max_dpi_stages = eeprom[addr::DPI_STAGE_COUNT as usize].clamp(1, DPI_STAGE_SLOTS as u8);
        let active_dpi_stage = eeprom[addr::DPI_ACTIVE_INDEX as usize].min(max_dpi_stages - 1);

        let mut dpi_stages = Vec::with_capacity(DPI_STAGE_SLOTS);
        for idx in 0..DPI_STAGE_SLOTS {
            let dpi_off = addr::DPI_TABLE as usize + idx * 4;
            let col_off = addr::DPI_COLORS as usize + idx * 4;
            let raw_dpi: [u8; 4] = eeprom[dpi_off..dpi_off + 4].try_into().unwrap();
            let raw_col: [u8; 4] = eeprom[col_off..col_off + 4].try_into().unwrap();

            let (dpi, checksum_valid) = decode_dpi_record(raw_dpi).unwrap_or((800, false));
            let color_checksum_valid = check_pair_checksum_4(raw_col);

            dpi_stages.push(DpiStage {
                index: idx as u8,
                enabled: idx < usize::from(max_dpi_stages),
                dpi,
                color_rgb: [raw_col[0], raw_col[1], raw_col[2]],
                checksum_valid,
                color_checksum_valid,
            });
        }

        let lod_mm = match eeprom[addr::LOD as usize] {
            2 => 2,
            _ => 1,
        };
        let debounce_ms = eeprom[addr::DEBOUNCE_MS as usize].clamp(1, 30);
        let motion_sync = eeprom[addr::MOTION_SYNC as usize] != 0;
        let angle_snapping = eeprom[addr::ANGLE_SNAPPING as usize] != 0;
        let ripple_control = eeprom[addr::RIPPLE_CONTROL as usize] != 0;
        let sensor_high_performance = eeprom[addr::SENSOR_MODE as usize] != 0;

        let sleep_raw = if check_pair_checksum(
            eeprom[addr::SLEEP_TIMEOUT_B as usize],
            eeprom[addr::SLEEP_TIMEOUT_B as usize + 1],
        ) {
            eeprom[addr::SLEEP_TIMEOUT_B as usize]
        } else {
            eeprom[addr::SLEEP_TIMEOUT_A as usize]
        };
        let sleep_timeout_seconds = u16::from(sleep_raw.max(1)) * 10;

        Ok(Self {
            polling_rate,
            max_dpi_stages,
            active_dpi_stage,
            dpi_stages,
            lod_mm,
            debounce_ms,
            motion_sync,
            angle_snapping,
            ripple_control,
            sensor_high_performance,
            sleep_timeout_seconds,
        })
    }

    /// Validates user-supplied configuration values before writing to EEPROM.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if !(1..=DPI_STAGE_SLOTS as u8).contains(&self.max_dpi_stages) {
            return Err(ProtocolError::InvalidConfigValue(format!(
                "max_dpi_stages must be 1..={DPI_STAGE_SLOTS}, got {}",
                self.max_dpi_stages
            )));
        }
        if self.active_dpi_stage >= self.max_dpi_stages {
            return Err(ProtocolError::InvalidConfigValue(format!(
                "active_dpi_stage {} must be < max_dpi_stages {}",
                self.active_dpi_stage, self.max_dpi_stages
            )));
        }
        if self.dpi_stages.len() != DPI_STAGE_SLOTS {
            return Err(ProtocolError::InvalidConfigValue(format!(
                "dpi_stages must contain {DPI_STAGE_SLOTS} slots"
            )));
        }
        if !(1..=2).contains(&self.lod_mm) {
            return Err(ProtocolError::InvalidConfigValue(format!(
                "lod_mm must be 1 or 2, got {}",
                self.lod_mm
            )));
        }
        if !(1..=30).contains(&self.debounce_ms) {
            return Err(ProtocolError::InvalidConfigValue(format!(
                "debounce_ms must be 1..=30, got {}",
                self.debounce_ms
            )));
        }
        if !(10..=1800).contains(&self.sleep_timeout_seconds) {
            return Err(ProtocolError::InvalidConfigValue(format!(
                "sleep_timeout_seconds must be 10..=1800, got {}",
                self.sleep_timeout_seconds
            )));
        }
        Ok(())
    }

    /// Computes minimal EEPROM write regions representing only fields changed relative to `prev`.
    pub fn diff_eeprom_regions(&self, prev: &Self) -> Vec<EepromRegion> {
        let mut out = Vec::new();

        if self.polling_rate != prev.polling_rate {
            out.push(EepromRegion {
                addr: addr::POLLING_RATE,
                data: encode_pair(self.polling_rate.to_mask()).to_vec(),
            });
        }
        if self.max_dpi_stages != prev.max_dpi_stages {
            out.push(EepromRegion {
                addr: addr::DPI_STAGE_COUNT,
                data: encode_pair(self.max_dpi_stages).to_vec(),
            });
        }
        if self.active_dpi_stage != prev.active_dpi_stage {
            out.push(EepromRegion {
                addr: addr::DPI_ACTIVE_INDEX,
                data: encode_pair(self.active_dpi_stage).to_vec(),
            });
        }
        if self.lod_mm != prev.lod_mm {
            out.push(EepromRegion {
                addr: addr::LOD,
                data: encode_pair(self.lod_mm).to_vec(),
            });
        }

        for idx in 0..DPI_STAGE_SLOTS {
            let cur_s = &self.dpi_stages[idx];
            let old_s = &prev.dpi_stages[idx];
            let cur_dpi = snap_dpi(cur_s.dpi);
            if cur_dpi != snap_dpi(old_s.dpi) || !old_s.checksum_valid {
                out.push(EepromRegion {
                    addr: addr::DPI_TABLE + (idx as u16) * 4,
                    data: encode_dpi_record(cur_dpi).to_vec(),
                });
            }
            if cur_s.color_rgb != old_s.color_rgb || !old_s.color_checksum_valid {
                out.push(EepromRegion {
                    addr: addr::DPI_COLORS + (idx as u16) * 4,
                    data: encode_color_record(cur_s.color_rgb).to_vec(),
                });
            }
        }

        if self.debounce_ms != prev.debounce_ms {
            out.push(EepromRegion {
                addr: addr::DEBOUNCE_MS,
                data: encode_pair(self.debounce_ms).to_vec(),
            });
        }
        if self.motion_sync != prev.motion_sync {
            out.push(EepromRegion {
                addr: addr::MOTION_SYNC,
                data: encode_pair(u8::from(self.motion_sync)).to_vec(),
            });
        }
        if self.angle_snapping != prev.angle_snapping {
            out.push(EepromRegion {
                addr: addr::ANGLE_SNAPPING,
                data: encode_pair(u8::from(self.angle_snapping)).to_vec(),
            });
        }
        if self.ripple_control != prev.ripple_control {
            out.push(EepromRegion {
                addr: addr::RIPPLE_CONTROL,
                data: encode_pair(u8::from(self.ripple_control)).to_vec(),
            });
        }
        if self.sensor_high_performance != prev.sensor_high_performance {
            out.push(EepromRegion {
                addr: addr::SENSOR_MODE,
                data: encode_pair(u8::from(self.sensor_high_performance)).to_vec(),
            });
        }
        let cur_sleep = ((self.sleep_timeout_seconds + 5) / 10).clamp(1, 180) as u8;
        let old_sleep = ((prev.sleep_timeout_seconds + 5) / 10).clamp(1, 180) as u8;
        if cur_sleep != old_sleep {
            let pair = encode_pair(cur_sleep).to_vec();
            out.push(EepromRegion {
                addr: addr::SLEEP_TIMEOUT_A,
                data: pair.clone(),
            });
            out.push(EepromRegion {
                addr: addr::SLEEP_TIMEOUT_B,
                data: pair,
            });
        }

        out
    }
}

fn check_pair_checksum_4(rec: [u8; 4]) -> bool {
    check_record4_checksum(rec)
}

/// Returns true if the given VID/PID pair belongs to a known VXE R1 SE Plus endpoint.
pub fn is_known_vxe_device(vid: u16, pid: u16) -> bool {
    (vid == VXE_VID
        && (pid == VXE_R1_SE_PLUS_WIRED_PID || pid == VXE_R1_SE_PLUS_WIRELESS_PID))
        || (vid == ALT_WIRELESS_VID && pid == ALT_WIRELESS_PID)
}

/// Classifies the connection mode for a known VID/PID pair.
pub fn classify_connection_mode(vid: u16, pid: u16) -> ConnectionMode {
    if vid == VXE_VID && pid == VXE_R1_SE_PLUS_WIRED_PID {
        ConnectionMode::Wired
    } else if (vid == VXE_VID && pid == VXE_R1_SE_PLUS_WIRELESS_PID)
        || (vid == ALT_WIRELESS_VID && pid == ALT_WIRELESS_PID)
    {
        ConnectionMode::Wireless24Ghz
    } else {
        ConnectionMode::Disconnected
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_request_matches_known_packet() {
        let pkt = build_battery_request();
        assert_eq!(
            pkt,
            [0x08, 0x04, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x49]
        );
        assert!(validate_packet(&pkt).is_ok());
    }

    #[test]
    fn parses_known_battery_response() {
        let resp = [
            0x08, 0x04, 0x00, 0x00, 0x00, 0x02, 0x23, 0x00, 0x0E, 0x94, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x82,
        ];
        let status = parse_battery_response(&resp).unwrap();
        assert_eq!(status.level_percent, 35);
        assert!(!status.wired);
        assert!(!status.charging);
        assert_eq!(status.voltage_mv, Some(3732));
    }

    #[test]
    fn eeprom_read_and_write_checksums_are_valid() {
        let read_pkt = build_eeprom_read_request(0x0000, 10).unwrap();
        assert!(validate_packet(&read_pkt).is_ok());

        let write_pkt = build_eeprom_write_request(addr::DEBOUNCE_MS, &encode_pair(4)).unwrap();
        assert_eq!(write_pkt[1], CommandId::SetEeprom as u8);
        assert_eq!(write_pkt[5], 2);
        assert_eq!(&write_pkt[6..8], &[0x04, 0x51]);
        assert!(validate_packet(&write_pkt).is_ok());
    }

    #[test]
    fn refuses_unsafe_eeprom_writes() {
        assert!(matches!(
            build_eeprom_write_request(0x0100, &[0x00, 0x55]),
            Err(ProtocolError::UnsafeEepromAddress { .. })
        ));
    }

    #[test]
    fn dpi_encode_decode_roundtrip() {
        for dpi in [50u16, 400, 800, 1600, 1900, 3800, 12_800, 16_000, 18_000] {
            let rec = encode_dpi_record(dpi);
            assert_eq!(decode_dpi_record(rec), Some((dpi, true)));
        }
        assert_eq!(encode_dpi_record(1900), [0x25, 0x25, 0x00, 0x0B]);
    }

    #[test]
    fn parses_live_vxe_r1_se_plus_dump_and_diffs_only_changed_fields() {
        let dump: [u8; 0xC0] = [
            0x01, 0x54, 0x01, 0x54, 0x00, 0x55, 0x00, 0x55, 0x00, 0x55, 0x01, 0x54, 0x25, 0x25,
            0x00, 0x0B, 0x25, 0x25, 0x00, 0x0B, 0x4B, 0x4B, 0x00, 0xBF, 0x4B, 0x4B, 0x00, 0xBF,
            0x4B, 0x4B, 0x00, 0xBF, 0x4B, 0x4B, 0x00, 0xBF, 0x4B, 0x4B, 0x00, 0xBF, 0x4B, 0x4B,
            0x00, 0xBF, 0x00, 0xD5, 0xFF, 0x81, 0x00, 0x00, 0xFF, 0x56, 0xFF, 0x00, 0xFF, 0x57,
            0xFF, 0x00, 0xFF, 0x57, 0xFF, 0x00, 0xFF, 0x57, 0xFF, 0x00, 0xFF, 0x57, 0xFF, 0x00,
            0xFF, 0x57, 0xFF, 0x00, 0xFF, 0x57, 0x01, 0x54, 0x10, 0x45, 0x03, 0x52, 0x01, 0x54,
            0xFF, 0x00, 0xFF, 0x57, 0x00, 0x55, 0x80, 0xD5, 0x03, 0x52, 0x00, 0x55, 0x01, 0x01,
            0x00, 0x53, 0x01, 0x02, 0x00, 0x52, 0x01, 0x04, 0x00, 0x50, 0x05, 0x00, 0x00, 0x50,
            0x05, 0x00, 0x00, 0x50, 0x02, 0x01, 0x00, 0x52, 0x00, 0x00, 0x00, 0x55, 0x00, 0x00,
            0x00, 0x55, 0x07, 0x00, 0x00, 0x4E, 0x02, 0x02, 0x00, 0x51, 0x02, 0x03, 0x00, 0x50,
            0x04, 0x0A, 0x03, 0x44, 0x00, 0x00, 0x00, 0x55, 0x00, 0x00, 0x00, 0x55, 0x00, 0x00,
            0x00, 0x55, 0x00, 0x00, 0x00, 0x55, 0x01, 0xFF, 0x00, 0xFF, 0x07, 0x09, 0x46, 0x00,
            0x55, 0x04, 0x51, 0x01, 0x54, 0x1E, 0x37, 0x01, 0x54, 0x01, 0x54, 0x00, 0x55, 0x01,
            0x54, 0x1E, 0x37, 0x01, 0x54, 0x0A, 0x4B, 0x00, 0x55, 0x00,
        ];

        let cfg = MouseConfig::from_eeprom_snapshot(&dump).unwrap();
        assert_eq!(cfg.polling_rate, PollingRate::Hz1000);
        assert_eq!(cfg.max_dpi_stages, 1);
        assert_eq!(cfg.active_dpi_stage, 0);
        assert_eq!(cfg.dpi_stages[0].dpi, 1900);
        assert_eq!(cfg.dpi_stages[0].color_rgb, [0x00, 0xD5, 0xFF]);
        assert_eq!(cfg.lod_mm, 1);
        assert_eq!(cfg.debounce_ms, 4);
        assert!(cfg.motion_sync);
        assert!(cfg.angle_snapping);
        assert!(cfg.ripple_control);
        assert!(cfg.sensor_high_performance);
        assert_eq!(cfg.sleep_timeout_seconds, 300);

        let mut modified = cfg.clone();
        modified.polling_rate = PollingRate::Hz500;
        modified.dpi_stages[0].dpi = 1600;
        let diff = modified.diff_eeprom_regions(&cfg);
        assert_eq!(diff.len(), 2);
        assert_eq!(diff[0].addr, addr::POLLING_RATE);
        assert_eq!(diff[0].data, vec![0x02, 0x53]);
        assert_eq!(diff[1].addr, addr::DPI_TABLE);
        assert_eq!(diff[1].data, vec![0x1F, 0x1F, 0x00, 0x17]);
    }
}
