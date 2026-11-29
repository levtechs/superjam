//! Lists the sound devices and what they can do. Opens no stream, makes no
//! sound and needs no permission.
use cpal::traits::{DeviceTrait, HostTrait};

fn main() {
    let host = cpal::default_host();
    for (what, dev) in [("output", host.default_output_device()), ("input", host.default_input_device())] {
        let Some(dev) = dev else {
            println!("default {what}: none");
            continue;
        };
        let name = dev.description().map(|d| d.name().to_string()).unwrap_or_default();
        println!("default {what}: {name}");
        let def = if what == "output" { dev.default_output_config() } else { dev.default_input_config() };
        match def {
            Ok(c) => println!("  now: {} Hz, {} channels, {:?}, buffer {:?}", c.sample_rate(), c.channels(), c.sample_format(), c.buffer_size()),
            Err(e) => println!("  now: {e}"),
        }
        let mut rows: Vec<String> = Vec::new();
        if what == "output" {
            if let Ok(cs) = dev.supported_output_configs() {
                for c in cs {
                    rows.push(format!("{}..{} Hz, {} ch, {:?}", c.min_sample_rate(), c.max_sample_rate(), c.channels(), c.sample_format()));
                }
            }
        } else if let Ok(cs) = dev.supported_input_configs() {
            for c in cs {
                rows.push(format!("{}..{} Hz, {} ch, {:?}", c.min_sample_rate(), c.max_sample_rate(), c.channels(), c.sample_format()));
            }
        }
        rows.dedup();
        for r in rows.iter().take(12) {
            println!("  can: {r}");
        }
    }
}
