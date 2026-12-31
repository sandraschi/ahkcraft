//! Takes the place of AutoHotkey in the bridge tests: gets a script path, stays alive a while,
//! shows nothing. It ends by itself, so a failed test leaves no process behind for long.

fn main() {
    std::thread::sleep(std::time::Duration::from_secs(60));
}
