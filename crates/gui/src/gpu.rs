//! Keeps the second graphics card of a laptop asleep. Listing the Vulkan devices wakes an
//! NVIDIA card, which costs battery and makes the window open almost two seconds later.

use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::Command;

const LIMIT: &str = "VK_LOADER_DRIVERS_DISABLE";

/// Anyone who sets one of these has already chosen a card or a driver.
const CHOICES: [&str; 5] = [
    LIMIT,
    "VK_DRIVER_FILES",
    "VK_ICD_FILENAMES",
    "GPUI_DEVICE_ID",
    "__NV_PRIME_RENDER_OFFLOAD",
];

/// Starts the program again without the NVIDIA driver when another card runs the screen.
/// Vulkan reads the setting from the environment, so it has to be there from the start.
pub fn use_the_display_card() {
    if CHOICES.iter().any(|name| std::env::var_os(name).is_some())
        || !nvidia_is_spare(Path::new("/sys/bus/pci/devices"))
    {
        return;
    }
    if let Ok(program) = std::env::current_exe() {
        // Only returns when it fails. Then the app still works, on both cards.
        let error = Command::new(program)
            .args(std::env::args_os().skip(1))
            .env(LIMIT, "*nvidia*")
            .exec();
        eprintln!("bluezdualpair: could not limit the graphics card: {error}");
    }
}

fn nvidia_is_spare(devices: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(devices) else {
        return false;
    };
    let (mut nvidia_spare, mut other_runs_screen) = (false, false);
    for card in entries.flatten().map(|entry| entry.path()) {
        // Only graphics cards have this file. It is 1 for the card that runs the screen.
        let Ok(boot) = std::fs::read_to_string(card.join("boot_vga")) else {
            continue;
        };
        let nvidia = std::fs::read_to_string(card.join("vendor"))
            .is_ok_and(|vendor| vendor.trim() == "0x10de");
        match (nvidia, boot.trim() == "1") {
            (true, true) => return false,
            (true, false) => nvidia_spare = true,
            (false, true) => other_runs_screen = true,
            (false, false) => {}
        }
    }
    nvidia_spare && other_runs_screen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spare(name: &str, cards: &[(&str, &str)]) -> bool {
        let root = std::env::temp_dir().join(format!("bdp-gpu-{}-{name}", std::process::id()));
        for (i, (vendor, boot)) in cards.iter().enumerate() {
            let card = root.join(i.to_string());
            std::fs::create_dir_all(&card).unwrap();
            std::fs::write(card.join("vendor"), format!("{vendor}\n")).unwrap();
            std::fs::write(card.join("boot_vga"), format!("{boot}\n")).unwrap();
        }
        let result = nvidia_is_spare(&root);
        std::fs::remove_dir_all(&root).unwrap();
        result
    }

    #[test]
    fn only_a_second_nvidia_card_is_left_out() {
        assert!(spare("hybrid", &[("0x10de", "0"), ("0x1002", "1")]));
        assert!(!spare("nvidia-screen", &[("0x10de", "1"), ("0x1002", "0")]));
        assert!(!spare("nvidia-only", &[("0x10de", "1")]));
        assert!(!spare("amd-only", &[("0x1002", "1")]));
        assert!(!spare("unclear", &[("0x10de", "0"), ("0x1002", "0")]));
    }
}
