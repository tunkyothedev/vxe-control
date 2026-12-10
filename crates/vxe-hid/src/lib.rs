//! HID transport, device enumeration, auto-switch Wired/2.4GHz, sleep/wake caching,
//! and verified CompX EEPROM read/write operations.

use hidapi::{HidApi, HidDevice, HidError};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use thiserror::Error;
use vxe_protocol::{
    build_battery_request, build_eeprom_read_request, build_eeprom_write_request,
    build_online_request, build_read_command, classify_connection_mode, is_known_vxe_device,
    parse_battery_response, parse_eeprom_read_response, parse_online_response, validate_packet,
    BatteryStatus, CommandId, ConnectionMode, MouseConfig, ProtocolError, CONTROL_USAGE,
    CONTROL_USAGE_PAGE, EEPROM_SNAPSHOT_LEN, MAX_DATA_LEN, PACKET_LEN, VXE_VID,
};

#[derive(Debug, Error)]
pub enum HidTransportError {
    #[error("HID API error: {0}")]
    Hid(#[from] HidError),
    #[error("protocol error: {0}")]
    Protocol(#[from] ProtocolError),
    #[error("no matching VXE HID control device found (UsagePage 0xFF02, Usage 0x0002)")]
    DeviceNotFound,
    #[error("timed out waiting for HID response (the wireless mouse may be sleeping; move or click it and retry)")]
    Timeout,
    #[error("EEPROM write verification failed at 0x{addr:04X}: wrote {expected:?}, read back {actual:?}")]
    ReadbackMismatch {
        addr: u16,
        expected: Vec<u8>,
        actual: Vec<u8>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HidEndpointInfo {
    pub vendor_id: u16,
    pub product_id: u16,
    pub connection_mode: ConnectionMode,
    pub interface_number: i32,
    pub usage_page: u16,
    pub usage: u16,
    pub release_number: u16,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub serial_number: Option<String>,
    pub path: String,
    pub is_vendor_defined: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReportDescriptorSummary {
    pub raw_bytes: Vec<u8>,
    pub report_ids: Vec<u8>,
    pub collections: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceSnapshot {
    pub connection_mode: ConnectionMode,
    pub vendor_id: Option<u16>,
    pub product_id: Option<u16>,
    pub product_name: Option<String>,
    pub firmware_version: Option<String>,
    pub battery: Option<BatteryStatus>,
    pub config: Option<MouseConfig>,
    pub config_stale: bool,
    pub status_message: String,
}

/// Enumerates HID endpoints. When `include_all_vxe_vid` is true, any device with VID 0x3554
/// is included even if its PID is not yet in the known list.
pub fn enumerate_endpoints(
    include_all_vxe_vid: bool,
) -> Result<Vec<HidEndpointInfo>, HidTransportError> {
    let api = HidApi::new()?;
    let mut endpoints = Vec::new();

    for dev in api.device_list() {
        let vid = dev.vendor_id();
        let pid = dev.product_id();
        let matches = is_known_vxe_device(vid, pid) || (include_all_vxe_vid && vid == VXE_VID);
        if !matches {
            continue;
        }

        let usage_page = dev.usage_page();
        endpoints.push(HidEndpointInfo {
            vendor_id: vid,
            product_id: pid,
            connection_mode: classify_connection_mode(vid, pid),
            interface_number: dev.interface_number(),
            usage_page,
            usage: dev.usage(),
            release_number: dev.release_number(),
            manufacturer: dev.manufacturer_string().map(str::to_owned),
            product: dev.product_string().map(str::to_owned),
            serial_number: dev.serial_number().map(str::to_owned),
            path: dev.path().to_string_lossy().into_owned(),
            is_vendor_defined: usage_page >= 0xFF00,
        });
    }

    endpoints.sort_by_key(|e| (e.vendor_id, e.product_id, e.interface_number, e.usage_page, e.usage));
    Ok(endpoints)
}

/// Finds the best available CompX control endpoint (Wired preferred over Wireless 2.4GHz).
pub fn find_preferred_control_endpoint() -> Result<Option<HidEndpointInfo>, HidTransportError> {
    let mut control_eps: Vec<HidEndpointInfo> = enumerate_endpoints(false)?
        .into_iter()
        .filter(|ep| ep.usage_page == CONTROL_USAGE_PAGE && ep.usage == CONTROL_USAGE)
        .collect();

    control_eps.sort_by_key(|ep| match ep.connection_mode {
        ConnectionMode::Wired => 0,
        ConnectionMode::Wireless24Ghz => 1,
        ConnectionMode::Disconnected => 2,
    });

    Ok(control_eps.into_iter().next())
}

/// Attempts a read-only open of a HID device path and reads its HID Report Descriptor if supported.
pub fn read_report_descriptor(path: &str) -> Result<Vec<u8>, HidTransportError> {
    let api = HidApi::new()?;
    let c_path = std::ffi::CString::new(path).map_err(|_| HidTransportError::DeviceNotFound)?;
    let device = api.open_path(c_path.as_c_str())?;
    let mut buf = vec![0u8; 4096];
    let len = device.get_report_descriptor(&mut buf)?;
    buf.truncate(len);
    Ok(buf)
}

/// Extracts basic HID Report IDs and top-level usage/report sizes from raw descriptor bytes.
pub fn summarize_report_descriptor(bytes: &[u8]) -> ReportDescriptorSummary {
    let mut report_ids = Vec::new();
    let mut collections = Vec::new();

    let mut i = 0usize;
    let mut current_usage_page: u32 = 0;
    let mut current_report_id: Option<u8> = None;
    let mut current_report_size: u32 = 0;
    let mut current_report_count: u32 = 0;

    while i < bytes.len() {
        let prefix = bytes[i];
        i += 1;

        if prefix == 0xFE {
            if i + 1 >= bytes.len() {
                break;
            }
            let data_size = bytes[i] as usize;
            i += 2 + data_size;
            continue;
        }

        let size_code = prefix & 0x03;
        let data_size = match size_code {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => 4,
        };
        if i + data_size > bytes.len() {
            break;
        }

        let mut val: u32 = 0;
        for b in 0..data_size {
            val |= (bytes[i + b] as u32) << (8 * b);
        }
        i += data_size;

        let item_type = (prefix >> 2) & 0x03;
        let tag = (prefix >> 4) & 0x0F;

        match (item_type, tag) {
            (1, 0x0) => current_usage_page = val,
            (1, 0x7) => current_report_size = val,
            (1, 0x8) => {
                let id = val as u8;
                current_report_id = Some(id);
                if !report_ids.contains(&id) {
                    report_ids.push(id);
                }
            }
            (1, 0x9) => current_report_count = val,
            (0, 0x8) | (0, 0x9) | (0, 0xB) => {
                let kind = match tag {
                    0x8 => "Input",
                    0x9 => "Output",
                    _ => "Feature",
                };
                let bits = current_report_size.saturating_mul(current_report_count);
                let id_str = current_report_id
                    .map(|id| format!("0x{id:02X}"))
                    .unwrap_or_else(|| "none".to_string());
                collections.push(format!(
                    "{kind}: report_id={id_str}, size={current_report_size}b x {current_report_count} ({} bytes), usage_page=0x{current_usage_page:04X}",
                    bits.div_ceil(8)
                ));
            }
            _ => {}
        }
    }

    ReportDescriptorSummary {
        raw_bytes: bytes.to_vec(),
        report_ids,
        collections,
    }
}

/// Active connection to the CompX vendor control HID collection (`UsagePage 0xFF02`, `Usage 0x0002`).
pub struct CompxControlDevice {
    device: HidDevice,
    pub endpoint: HidEndpointInfo,
}

impl CompxControlDevice {
    /// Opens a specific control endpoint.
    pub fn open_endpoint(endpoint: HidEndpointInfo) -> Result<Self, HidTransportError> {
        let api = HidApi::new()?;
        let c_path =
            std::ffi::CString::new(endpoint.path.as_str()).map_err(|_| HidTransportError::DeviceNotFound)?;
        let device = api.open_path(c_path.as_c_str())?;
        Ok(Self { device, endpoint })
    }

    /// Opens the preferred VXE CompX control interface (Wired first if present, else Wireless).
    pub fn open_preferred() -> Result<Self, HidTransportError> {
        let endpoint = find_preferred_control_endpoint()?.ok_or(HidTransportError::DeviceNotFound)?;
        Self::open_endpoint(endpoint)
    }

    fn drain_pending_reports(&self) {
        let mut scratch = [0u8; 64];
        while let Ok(n) = self.device.read_timeout(&mut scratch, 0) {
            if n == 0 {
                break;
            }
        }
    }

    /// Sends a 17-byte Output Report (`0x08`) and waits up to `timeout` for a matching response.
    pub fn transact(
        &self,
        request: &[u8; PACKET_LEN],
        expected_cmd: CommandId,
        expected_addr: Option<u16>,
        timeout: Duration,
    ) -> Result<[u8; PACKET_LEN], HidTransportError> {
        self.drain_pending_reports();
        self.device.write(request)?;

        let deadline = Instant::now() + timeout;
        let mut buf = [0u8; 64];

        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(HidTransportError::Timeout);
            }
            let wait_ms = remaining.as_millis().min(i32::MAX as u128) as i32;
            let read_len = self.device.read_timeout(&mut buf, wait_ms)?;
            if read_len == 0 {
                return Err(HidTransportError::Timeout);
            }
            if read_len < PACKET_LEN {
                continue;
            }
            let Ok(pkt) = validate_packet(&buf[..read_len]) else {
                continue;
            };
            if pkt[1] != expected_cmd as u8 {
                continue;
            }
            if let Some(addr) = expected_addr {
                let resp_addr = u16::from_be_bytes([pkt[3], pkt[4]]);
                if resp_addr != addr {
                    continue;
                }
            }
            return Ok(pkt);
        }
    }

    /// Reads battery status (`0x04`) and wireless online status (`0x03`) if on 2.4GHz.
    pub fn read_battery(&self) -> Result<(BatteryStatus, [u8; PACKET_LEN]), HidTransportError> {
        let batt_req = build_battery_request();
        let batt_pkt = self.transact(
            &batt_req,
            CommandId::GetBatteryLevel,
            None,
            Duration::from_millis(500),
        )?;
        let mut status = parse_battery_response(&batt_pkt)?;

        if self.endpoint.connection_mode == ConnectionMode::Wireless24Ghz {
            let online_req = build_online_request();
            if let Ok(online_pkt) = self.transact(
                &online_req,
                CommandId::GetWirelessMouseOnline,
                None,
                Duration::from_millis(300),
            ) {
                if let Ok(online) = parse_online_response(&online_pkt) {
                    status.online = Some(online);
                    status.sleeping = !online;
                }
            }
        } else {
            status.online = Some(true);
            status.sleeping = false;
        }

        Ok((status, batt_pkt))
    }

    /// Queries the firmware/device version (`0x12`), returning formatted `MM.mm` or raw bytes.
    pub fn read_version_raw(&self) -> Result<[u8; PACKET_LEN], HidTransportError> {
        let req = build_read_command(CommandId::GetMouseVersion, 0, 0)?;
        self.transact(
            &req,
            CommandId::GetMouseVersion,
            None,
            Duration::from_millis(400),
        )
    }

    pub fn read_firmware_version(&self) -> Option<String> {
        let pkt = self.read_version_raw().ok()?;
        let len = usize::from(pkt[5]);
        if len >= 2 {
            Some(format!("{:02X}.{:02X}", pkt[6], pkt[7]))
        } else {
            None
        }
    }

    /// Safely reads `total_len` bytes from CompX EEPROM starting at `start_addr` in 10-byte chunks.
    pub fn read_eeprom_range(
        &self,
        start_addr: u16,
        total_len: usize,
    ) -> Result<Vec<u8>, HidTransportError> {
        let mut out = Vec::with_capacity(total_len);
        let mut offset = 0usize;

        while offset < total_len {
            let chunk_len = (total_len - offset).min(MAX_DATA_LEN) as u8;
            let addr = start_addr + offset as u16;
            let req = build_eeprom_read_request(addr, chunk_len)?;
            let pkt = self.transact(
                &req,
                CommandId::GetEeprom,
                Some(addr),
                Duration::from_millis(500),
            )?;
            let (_, data) = parse_eeprom_read_response(&pkt)?;
            out.extend_from_slice(&data);
            offset += usize::from(chunk_len);
        }

        Ok(out)
    }

    /// Reads the complete `0x00..0xC0` EEPROM snapshot and decodes `MouseConfig`.
    pub fn read_config(&self) -> Result<MouseConfig, HidTransportError> {
        let eeprom = self.read_eeprom_range(0x0000, EEPROM_SNAPSHOT_LEN)?;
        Ok(MouseConfig::from_eeprom_snapshot(&eeprom)?)
    }

    /// Writes up to 10 bytes to a safe EEPROM config address (`0x00..=0xBC`) and verifies read-back.
    pub fn write_eeprom_verified(&self, address: u16, data: &[u8]) -> Result<(), HidTransportError> {
        let req = build_eeprom_write_request(address, data)?;
        self.transact(
            &req,
            CommandId::SetEeprom,
            Some(address),
            Duration::from_millis(600),
        )?;

        std::thread::sleep(Duration::from_millis(35));
        let readback = self.read_eeprom_range(address, data.len())?;
        if readback != data {
            return Err(HidTransportError::ReadbackMismatch {
                addr: address,
                expected: data.to_vec(),
                actual: readback,
            });
        }
        Ok(())
    }

    /// Reads current EEPROM state, diffs only changed fields, writes them, and returns the updated config.
    pub fn apply_config(&self, next: &MouseConfig) -> Result<MouseConfig, HidTransportError> {
        next.validate()?;
        let current = self.read_config()?;
        let regions = next.diff_eeprom_regions(&current);

        for region in &regions {
            self.write_eeprom_verified(region.addr, &region.data)?;
        }

        self.read_config()
    }
}

/// Stateful connection manager supporting automatic Wired <-> 2.4GHz switching and Sleep/Wake caching.
pub struct VxeDeviceManager {
    active: Option<CompxControlDevice>,
    cached_battery: Option<BatteryStatus>,
    cached_config: Option<MouseConfig>,
    cached_firmware: Option<String>,
    was_sleeping: bool,
}

impl Default for VxeDeviceManager {
    fn default() -> Self {
        Self::new()
    }
}

impl VxeDeviceManager {
    pub fn new() -> Self {
        Self {
            active: None,
            cached_battery: None,
            cached_config: None,
            cached_firmware: None,
            was_sleeping: false,
        }
    }

    fn ensure_preferred_device(&mut self) -> Result<bool, HidTransportError> {
        let preferred = find_preferred_control_endpoint()?;
        match (self.active.as_ref(), preferred) {
            (Some(cur), Some(pref)) if cur.endpoint.path == pref.path => Ok(false),
            (_, Some(pref)) => {
                let opened = CompxControlDevice::open_endpoint(pref)?;
                self.active = Some(opened);
                self.cached_firmware = None;
                Ok(true)
            }
            (_, None) => {
                self.active = None;
                self.cached_firmware = None;
                Err(HidTransportError::DeviceNotFound)
            }
        }
    }

    fn reset_connection(&mut self) {
        self.active = None;
    }

    /// Polls device presence, battery, sleep state, and syncs configuration when needed.
    pub fn poll_snapshot(&mut self, force_config_refresh: bool) -> DeviceSnapshot {
        let switched = match self.ensure_preferred_device() {
            Ok(s) => s,
            Err(_) => {
                self.cached_battery = None;
                self.cached_config = None;
                self.was_sleeping = false;
                return DeviceSnapshot {
                    connection_mode: ConnectionMode::Disconnected,
                    vendor_id: None,
                    product_id: None,
                    product_name: None,
                    firmware_version: None,
                    battery: None,
                    config: None,
                    config_stale: false,
                    status_message: "No VXE R1 SE Plus device detected".to_string(),
                };
            }
        };

        let dev = self.active.as_ref().unwrap();
        let mode = dev.endpoint.connection_mode;
        let vid = dev.endpoint.vendor_id;
        let pid = dev.endpoint.product_id;
        let product_name = dev.endpoint.product.clone();

        let battery_res = dev.read_battery();
        let battery = match battery_res {
            Ok((mut batt, _)) => {
                // In 2.4GHz sleep state, keep the last valid percentage/voltage if dongle reports 0.
                if batt.sleeping {
                    if let Some(prev) = self.cached_battery {
                        if batt.level_percent == 0 {
                            batt.level_percent = prev.level_percent;
                        }
                        if batt.voltage_mv.is_none() {
                            batt.voltage_mv = prev.voltage_mv;
                        }
                    }
                } else {
                    self.cached_battery = Some(batt);
                }
                Some(batt)
            }
            Err(_) => {
                self.reset_connection();
                return DeviceSnapshot {
                    connection_mode: ConnectionMode::Disconnected,
                    vendor_id: None,
                    product_id: None,
                    product_name: None,
                    firmware_version: None,
                    battery: self.cached_battery,
                    config: self.cached_config.clone(),
                    config_stale: true,
                    status_message: "Device disconnected during poll".to_string(),
                };
            }
        };

        let is_sleeping = battery.is_some_and(|b| b.sleeping);
        let woke_up = self.was_sleeping && !is_sleeping;
        self.was_sleeping = is_sleeping;

        let dev = self.active.as_ref().unwrap();
        if self.cached_firmware.is_none() && !is_sleeping {
            self.cached_firmware = dev.read_firmware_version();
        }

        let mut config_stale = false;
        if !is_sleeping && (force_config_refresh || switched || woke_up || self.cached_config.is_none())
        {
            match dev.read_config() {
                Ok(cfg) => self.cached_config = Some(cfg),
                Err(_) => config_stale = self.cached_config.is_some(),
            }
        } else if is_sleeping {
            config_stale = true;
        }

        let status_message = if is_sleeping {
            "Mouse is sleeping (showing cached battery/config)".to_string()
        } else {
            match mode {
                ConnectionMode::Wired => "Connected via USB-C".to_string(),
                ConnectionMode::Wireless24Ghz => "Connected via 2.4GHz Dongle".to_string(),
                ConnectionMode::Disconnected => "Disconnected".to_string(),
            }
        };

        DeviceSnapshot {
            connection_mode: mode,
            vendor_id: Some(vid),
            product_id: Some(pid),
            product_name,
            firmware_version: self.cached_firmware.clone(),
            battery,
            config: self.cached_config.clone(),
            config_stale,
            status_message,
        }
    }

    /// Applies updated configuration with wake retry & read-back verification.
    pub fn apply_config(&mut self, next: &MouseConfig) -> Result<DeviceSnapshot, HidTransportError> {
        self.ensure_preferred_device()?;
        let dev = self.active.as_ref().ok_or(HidTransportError::DeviceNotFound)?;
        let updated = dev.apply_config(next)?;
        self.cached_config = Some(updated);
        Ok(self.poll_snapshot(false))
    }
}
