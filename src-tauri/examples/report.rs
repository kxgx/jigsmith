//! Parse a PCB STEP model, report what JigSmith sees, and optionally build the
//! fixture to an STL — the same pipeline the app runs.
//!
//! ```text
//! cargo run --release --example report -- "board.step" [--dump] [--cyl] [--jig out.stl]
//! ```

use jigsmith_lib::tht::{design_from_step, report, save_design_stl, step, step_assembly};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .expect("usage: report <board.step> [--dump] [--cyl] [--jig out.stl]");
    let rest: Vec<String> = args.collect();
    let dump = rest.iter().any(|a| a == "--dump");
    let cyl = rest.iter().any(|a| a == "--cyl");
    let pockets = rest.iter().any(|a| a == "--pockets");
    let jig = rest
        .iter()
        .position(|a| a == "--jig")
        .and_then(|i| rest.get(i + 1))
        .cloned();

    if dump || cyl {
        let (doc, _) = step::parse_file(&path).expect("parse");
        let (solids, _) = step_assembly::world_solids(&doc);
        if dump {
            println!("#,minx,miny,minz,maxx,maxy,maxz,dx,dy,dz");
            for (i, s) in solids.iter().enumerate() {
                let b = s.bounds;
                let size = b.size();
                println!(
                    "{},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4}",
                    i,
                    b.min[0],
                    b.min[1],
                    b.min[2],
                    b.max[0],
                    b.max[1],
                    b.max[2],
                    size[0],
                    size[1],
                    size[2]
                );
            }
        }
        if cyl {
            let board_idx = (0..solids.len())
                .filter(|i| {
                    let size = solids[*i].bounds.size();
                    size[2] > 0.4 && size[2] < 5.0
                })
                .max_by(|a, b| {
                    let sa = solids[*a].bounds.size();
                    let sb = solids[*b].bounds.size();
                    (sa[0] * sa[1]).partial_cmp(&(sb[0] * sb[1])).unwrap()
                })
                .expect("board");
            let board = solids[board_idx].bounds;
            println!(
                "#board {board_idx} z {:.3}..{:.3}",
                board.min[2], board.max[2]
            );
            println!("#,cx,cy,cz,r");
            for c in doc.vertical_cylinders(&board) {
                println!(
                    ",{:.3},{:.3},{:.3},{:.3}",
                    c.center[0], c.center[1], c.center[2], c.radius
                );
            }
        }
        return;
    }

    match report(&path) {
        Ok(r) => {
            println!("file      : {path}");
            println!("solids    : {}", r.solids);
            match r.board {
                Some(b) => println!("board     : {:.3} x {:.3} x {:.3} mm", b[0], b[1], b[2]),
                None => println!("board     : NOT FOUND"),
            }
            println!("components: {}", r.components);
            println!("  THT     : {}", r.tht);
            println!("  SMD     : {}", r.components - r.tht);
            println!("holes     : {}", r.holes);
            println!("flipped   : {}", r.flipped);
            println!("parse     : {} ms", r.millis);
            for note in r.notes {
                println!("note      : {note}");
            }
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }

    if pockets {
        match design_from_step(&path, &Default::default()) {
            Ok((design, _)) => {
                println!("#,x0,y0,x1,y1,top");
                for p in &design.plate.pockets {
                    println!(
                        "{:.3},{:.3},{:.3},{:.3},{:.3}",
                        p.rect.x0, p.rect.y0, p.rect.x1, p.rect.y1, p.top
                    );
                }
            }
            Err(e) => eprintln!("error: {e}"),
        }
        return;
    }

    if let Some(out) = jig {
        let started = std::time::Instant::now();
        match design_from_step(&path, &Default::default()) {
            Ok((design, stats)) => {
                println!(
                    "fixture   : {:.1} x {:.1} x {:.1} mm, {} THT pockets, {} merged SMD pockets, {} components",
                    stats.plate_w, stats.plate_d, stats.plate_t, stats.tht_pockets, stats.smd_pockets, stats.components
                );
                match save_design_stl(&design, &out) {
                    Ok(tris) => println!(
                        "wrote     : {out} ({tris} triangles, {} ms)",
                        started.elapsed().as_millis()
                    ),
                    Err(e) => eprintln!("error: {e}"),
                }
            }
            Err(e) => eprintln!("error: {e}"),
        }
    }
}
