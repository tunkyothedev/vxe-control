use anyhow::{anyhow, Result};
use clap::{Parser, Subcommand};
use vxe_hid::{
    enumerate_endpoints, read_report_descriptor, summarize_report_descriptor, CompxControlDevice,
};
use vxe_protocol::{
    check_pair_checksum, snap_dpi, MouseConfig, PollingRate, EEPROM_SNAPSHOT_LEN,
};

#[derive(Parser)]
#[command(name = "vxe-cli", about = "Safe HID probe and CLI for VXE R1 SE Plus")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Read-only scan of VXE HID interfaces and optional HID report descriptors
    Probe {
        /// Include all devices with VID 0x3554 (not just known PIDs)
        #[arg(long)]
        all_vxe: bool,
        /// Attempt to read and summarize HID Report Descriptor for each endpoint
        #[arg(long)]
        descriptor: bool,
        /// Output JSON instead of human-readable text
        #[arg(long)]
        json: bool,
    },
    /// Read-only query of battery percentage, charging state, voltage, and link state
    Battery {
        /// Include raw 17-byte hex packets
        #[arg(long)]
        raw: bool,
        /// Output JSON
        #[arg(long)]
        json: bool,
    },
    /// Read-only dump and decode of current EEPROM configuration (DPI, polling rate, debounce, etc.)
    Config {
        /// Print full hex dump of EEPROM range 0x00..0xC0
        #[arg(long)]
        dump_eeprom: bool,
        /// Output JSON
        #[arg(long)]
        json: bool,
    },
    /// Set polling rate (125, 250, 500, 1000 Hz) with read-back verification
    SetPolling {
        hz: u16,
    },
    /// Set DPI (and optional RRGGBB LED color) for stage 1..8 with read-back verification
    SetDpi {
        stage: u8,
        dpi: u16,
        #[arg(long)]
        color: Option<String>,
    },
    /// Set active DPI stage count (1..8) and optionally active stage (1..8)
    SetDpiStages {
        count: u8,
        #[arg(long)]
        active: Option<u8>,
    },
    /// Set click debounce time in milliseconds (1..30)
    SetDebounce {
        ms: u8,
    },
    /// Set lift-off distance (1 or 2 mm)
    SetLod {
        mm: u8,
    },
    /// Set sleep timeout in seconds (10..1800, rounded to 10s steps)
    SetSleep {
        seconds: u16,
    },
    /// Set sensor flags (motion sync, angle snapping, ripple control, high performance)
    SetSensor {
        #[arg(long)]
        motion_sync: Option<bool>,
        #[arg(long)]
        angle_snap: Option<bool>,
        #[arg(long)]
        ripple: Option<bool>,
        #[arg(long)]
        high_perf: Option<bool>,
    },
}

fn format_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_hex_color(s: &str) -> Result<[u8; 3]> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return Err(anyhow!("color must be 6 hex digits (RRGGBB), got '{s}'"));
    }
    let r = u8::from_str_radix(&hex[0..2], 16)?;
    let g = u8::from_str_radix(&hex[2..4], 16)?;
    let b = u8::from_str_radix(&hex[4..6], 16)?;
    Ok([r, g, b])
}

fn apply_and_print(dev: &CompxControlDevice, next: MouseConfig) -> Result<()> {
    let updated = dev.apply_config(&next)?;
    println!("Verified update:");
    println!("  Polling Rate : {} Hz", updated.polling_rate as u16);
    println!(
        "  DPI Stages   : {} enabled, active stage {}",
        updated.max_dpi_stages,
        updated.active_dpi_stage + 1
    );
    for st in updated.dpi_stages.iter().take(usize::from(updated.max_dpi_stages)) {
        println!(
            "    Stage {}: {} DPI | LED #{:02X}{:02X}{:02X}",
            st.index + 1,
            st.dpi,
            st.color_rgb[0],
            st.color_rgb[1],
            st.color_rgb[2]
        );
    }
    println!(
        "  LOD / Debounce: {} mm / {} ms",
        updated.lod_mm, updated.debounce_ms
    );
    println!(
        "  Sensor       : motion_sync={}, angle_snap={}, ripple={}, high_perf={}",
        updated.motion_sync,
        updated.angle_snapping,
        updated.ripple_control,
        updated.sensor_high_performance
    );
    println!("  Sleep        : {} s", updated.sleep_timeout_seconds);
    Ok(())
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Probe {
            all_vxe,
            descriptor,
            json,
        } => {
            let endpoints = enumerate_endpoints(all_vxe)?;

            if json {
                println!("{}", serde_json::to_string_pretty(&endpoints)?);
                return Ok(());
            }

            if endpoints.is_empty() {
                println!("No VXE HID endpoints found (VID 0x3554 / PID 0xF58F, 0xF58E, 0x373B:0x1085).");
                return Ok(());
            }

            println!("Found {} HID endpoint(s):", endpoints.len());
            for (idx, ep) in endpoints.iter().enumerate() {
                println!(
                    "\n[{idx}] VID:PID = {:04X}:{:04X} | Mode = {:?} | IF = {} | UsagePage = 0x{:04X} | Usage = 0x{:04X}{}",
                    ep.vendor_id,
                    ep.product_id,
                    ep.connection_mode,
                    ep.interface_number,
                    ep.usage_page,
                    ep.usage,
                    if ep.is_vendor_defined { " [VENDOR]" } else { "" }
                );
                if let Some(product) = &ep.product {
                    println!("    Product : {product}");
                }
                if let Some(mfg) = &ep.manufacturer {
                    println!("    Vendor  : {mfg}");
                }
                if let Some(serial) = &ep.serial_number {
                    println!("    Serial  : {serial}");
                }
                println!("    Path    : {}", ep.path);

                if descriptor {
                    match read_report_descriptor(&ep.path) {
                        Ok(raw) => {
                            let summary = summarize_report_descriptor(&raw);
                            println!("    DescLen : {} bytes", raw.len());
                            if !summary.report_ids.is_empty() {
                                let ids: Vec<String> = summary
                                    .report_ids
                                    .iter()
                                    .map(|id| format!("0x{id:02X}"))
                                    .collect();
                                println!("    ReportID: {}", ids.join(", "));
                            }
                            for item in &summary.collections {
                                println!("    Report  : {item}");
                            }
                        }
                        Err(err) => {
                            println!("    DescErr : {err}");
                        }
                    }
                }
            }
        }
        Commands::Battery { raw, json } => {
            let dev = CompxControlDevice::open_preferred()?;
            let (status, pkt) = dev.read_battery()?;

            if json {
                println!("{}", serde_json::to_string_pretty(&status)?);
                return Ok(());
            }

            println!(
                "Device  : {:04X}:{:04X} ({:?})",
                dev.endpoint.vendor_id, dev.endpoint.product_id, dev.endpoint.connection_mode
            );
            println!("Battery : {}%", status.level_percent);
            println!("Wired   : {}", status.wired);
            println!("Charging: {}", status.charging);
            if let Some(mv) = status.voltage_mv {
                println!("Voltage : {} mV ({:.3} V)", mv, f64::from(mv) / 1000.0);
            }
            if let Some(online) = status.online {
                println!(
                    "Mouse   : {}",
                    if online {
                        "Online (awake)"
                    } else {
                        "Offline / sleeping"
                    }
                );
            }
            if raw {
                println!("Raw 0x04: {}", format_hex(&pkt));
                if let Ok(ver) = dev.read_version_raw() {
                    println!("Raw 0x12: {}", format_hex(&ver));
                }
            }
        }
        Commands::Config { dump_eeprom, json } => {
            let dev = CompxControlDevice::open_preferred()?;
            let eeprom = dev.read_eeprom_range(0x0000, EEPROM_SNAPSHOT_LEN)?;
            let cfg = MouseConfig::from_eeprom_snapshot(&eeprom)?;

            if json {
                println!("{}", serde_json::to_string_pretty(&cfg)?);
                return Ok(());
            }

            println!(
                "Device         : {:04X}:{:04X} ({:?})",
                dev.endpoint.vendor_id, dev.endpoint.product_id, dev.endpoint.connection_mode
            );
            println!(
                "Polling Rate   : {} Hz (raw=0x{:02X}, crc_ok={})",
                cfg.polling_rate as u16,
                eeprom[0x00],
                check_pair_checksum(eeprom[0x00], eeprom[0x01])
            );
            println!(
                "DPI Stages     : {} active stage(s) (crc_ok={}), current={} (crc_ok={})",
                cfg.max_dpi_stages,
                check_pair_checksum(eeprom[0x02], eeprom[0x03]),
                cfg.active_dpi_stage + 1,
                check_pair_checksum(eeprom[0x04], eeprom[0x05]),
            );

            for st in &cfg.dpi_stages {
                let marker = if st.index == cfg.active_dpi_stage {
                    "*"
                } else {
                    " "
                };
                let state = if st.enabled { "ON " } else { "off" };
                println!(
                    "  [{marker}] Stage {} ({state}): {:>5} DPI (crc={}) | LED #{:02X}{:02X}{:02X} (col_crc={})",
                    st.index + 1,
                    st.dpi,
                    st.checksum_valid,
                    st.color_rgb[0],
                    st.color_rgb[1],
                    st.color_rgb[2],
                    st.color_checksum_valid,
                );
            }

            println!(
                "LOD (0x0A)     : {} mm (crc_ok={})",
                cfg.lod_mm,
                check_pair_checksum(eeprom[0x0A], eeprom[0x0B])
            );
            println!(
                "Debounce (0xA9): {} ms (crc_ok={})",
                cfg.debounce_ms,
                check_pair_checksum(eeprom[0xA9], eeprom[0xAA])
            );
            println!(
                "Sensor         : MotionSync={}, AngleSnap={}, Ripple={}, HighPerf={}",
                cfg.motion_sync, cfg.angle_snapping, cfg.ripple_control, cfg.sensor_high_performance
            );
            println!(
                "Sleep (0xAD/B7): {} s (crc_ok={})",
                cfg.sleep_timeout_seconds,
                check_pair_checksum(eeprom[0xB7], eeprom[0xB8])
            );

            if dump_eeprom {
                println!("\nEEPROM Dump (0x00..0xC0):");
                for (row, chunk) in eeprom.chunks(16).enumerate() {
                    println!("  0x{:02X}: {}", row * 16, format_hex(chunk));
                }
            }
        }
        Commands::SetPolling { hz } => {
            let rate = PollingRate::from_hz(hz)
                .ok_or_else(|| anyhow!("polling rate must be 125, 250, 500, or 1000"))?;
            let dev = CompxControlDevice::open_preferred()?;
            let mut cfg = dev.read_config()?;
            cfg.polling_rate = rate;
            apply_and_print(&dev, cfg)?;
        }
        Commands::SetDpi { stage, dpi, color } => {
            if !(1..=8).contains(&stage) {
                return Err(anyhow!("stage must be 1..=8"));
            }
            let dev = CompxControlDevice::open_preferred()?;
            let mut cfg = dev.read_config()?;
            let idx = usize::from(stage - 1);
            cfg.dpi_stages[idx].dpi = snap_dpi(dpi);
            if let Some(col_str) = color {
                cfg.dpi_stages[idx].color_rgb = parse_hex_color(&col_str)?;
            }
            apply_and_print(&dev, cfg)?;
        }
        Commands::SetDpiStages { count, active } => {
            if !(1..=8).contains(&count) {
                return Err(anyhow!("count must be 1..=8"));
            }
            let dev = CompxControlDevice::open_preferred()?;
            let mut cfg = dev.read_config()?;
            cfg.max_dpi_stages = count;
            if let Some(a) = active {
                if !(1..=count).contains(&a) {
                    return Err(anyhow!("active stage must be 1..={count}"));
                }
                cfg.active_dpi_stage = a - 1;
            } else if cfg.active_dpi_stage >= count {
                cfg.active_dpi_stage = count - 1;
            }
            apply_and_print(&dev, cfg)?;
        }
        Commands::SetDebounce { ms } => {
            let dev = CompxControlDevice::open_preferred()?;
            let mut cfg = dev.read_config()?;
            cfg.debounce_ms = ms;
            apply_and_print(&dev, cfg)?;
        }
        Commands::SetLod { mm } => {
            let dev = CompxControlDevice::open_preferred()?;
            let mut cfg = dev.read_config()?;
            cfg.lod_mm = mm;
            apply_and_print(&dev, cfg)?;
        }
        Commands::SetSleep { seconds } => {
            let dev = CompxControlDevice::open_preferred()?;
            let mut cfg = dev.read_config()?;
            cfg.sleep_timeout_seconds = seconds;
            apply_and_print(&dev, cfg)?;
        }
        Commands::SetSensor {
            motion_sync,
            angle_snap,
            ripple,
            high_perf,
        } => {
            let dev = CompxControlDevice::open_preferred()?;
            let mut cfg = dev.read_config()?;
            if let Some(v) = motion_sync {
                cfg.motion_sync = v;
            }
            if let Some(v) = angle_snap {
                cfg.angle_snapping = v;
            }
            if let Some(v) = ripple {
                cfg.ripple_control = v;
            }
            if let Some(v) = high_perf {
                cfg.sensor_high_performance = v;
            }
            apply_and_print(&dev, cfg)?;
        }
    }

    Ok(())
}
