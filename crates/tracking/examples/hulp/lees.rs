/// Leest referenties uit een Studiopakket (namen met een komma ertussen), met de functie die een los
/// beeld grijs maakt.
fn lees(pakket: &std::path::Path, namen: &str) -> (Vec<tracking::Referentie>, impl Fn(&std::path::Path) -> tracking::Beeld) {
    use glam::{DMat3, DVec3};
    let studio: serde_json::Value = serde_json::from_slice(&std::fs::read(pakket.join("studio.json")).expect("studio.json")).expect("json");
    let grijs = |p: &std::path::Path| {
        let b = image::open(p).expect("beeld").to_luma8();
        tracking::Beeld::nieuw(b.width() as usize, b.height() as usize, b.into_raw())
    };
    let g = |v: &serde_json::Value| v.as_f64().unwrap_or_default();
    let stap = g(&studio["diepte_stap_m"]) as f32;
    let referenties = namen
        .split(',')
        .map(|naam| {
            let r = studio["referenties"].as_array().expect("referenties").iter().find(|r| r["naam"] == naam).expect("referentie");
            let s = &r["stand"];
            let kijk = tracking::Kijk {
                positie: DVec3::new(g(&s["positie"][0]), g(&s["positie"][1]), g(&s["positie"][2])),
                draaiing: DMat3::from_rotation_y(g(&s["draai"])) * DMat3::from_rotation_x(g(&s["helling"])) * DMat3::from_rotation_z(g(&r["kanteling"])),
                half: (g(&s["beeldhoek"]) / 2.0).tan(),
            };
            let diepte = image::open(pakket.join(r["diepte"].as_str().expect("diepte"))).expect("diepte").to_luma16().into_raw();
            let beeld = grijs(&pakket.join(r["beeld"].as_str().expect("beeld")));
            tracking::Referentie { beeld, diepte: diepte.into_iter().map(|d| f32::from(d) * stap).collect(), kijk }
        })
        .collect();
    (referenties, grijs)
}
