//! Times reading the Valhalla plugins' preset files and prints what was found (`cargo run --release -p noteline-core
//! --example vpresets`): how many each, their groups, one preset's settings.
use noteline_core::aufx::files;
fn main() {
    for (id, name) in [("aufx:sMas:oDin", "ValhallaSupermassive"), ("aufx:dLay:oDin", "ValhallaDelay"), ("aufx:plat:oDin", "ValhallaPlate"), ("aufx:Hero:oDin", "ValhallaFutureVerb")] {
        let t = std::time::Instant::now();
        let f = files::read(&files::roots(id, name));
        println!("{name}: {} presets in {:.1} ms; groups {:?}", f.len(), t.elapsed().as_secs_f64() * 1e3, files::tabs(&f));
        if let Some(p) = f.first() { println!("  first: {} ({} / {}): {:?}", p.path, p.tab, p.sub, &p.values[..p.values.len().min(4)]); }
    }
}
