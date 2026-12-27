mod lyrics;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    lyrics::run_console()
}
