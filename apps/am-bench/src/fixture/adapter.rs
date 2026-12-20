//! Effective isolation capacitances for the 20 V input supply. The existing
//! environment and probe provide the RF return, with no receiver-node drive.
use super::{Fixture, Json, Result, json, num, text};
pub(super) fn install(f: &mut Fixture) -> Result<()> {
    let mut p: Json = serde_json::from_str(include_str!("../../calibration/s9018/adapter.json"))
        .map_err(|e| e.to_string())?;
    p["output_v"] = f.get("DP.USB")["volt"].clone();
    let gate_a = num(&p, "gate_charge_c") * num(f.get("DP.bridge"), "frequency");
    // Separate the environmental reference from DP100's negative terminal.
    // An equivalent primary common represents the external RF return.
    for part in &mut f.parts {
        let id = text(part, "ref");
        if id == "surface" {
            part["pins"][10] = json!("pd_ref");
        } else if id.starts_with("Tile.return") || id == "externalFeed" {
            part["pins"][1] = json!("pd_ref");
        }
    }
    f.parts.extend([
        json!({"ref":"DP.gateLoad","type":"CurrentSource","pins":["power/dp/vin","0"],"params":{"ampere":gate_a}}),
        json!({"ref":"PD.switch","type":"Flyback","pins":["pd_drain","pd_ref"],"params":p}),
        json!({"ref":"PD.Cps","type":"ParasiticCapacitor","pins":["pd_drain","0"],"params":{"farad":p["coupling_f"]}}),
        json!({"ref":"PD.Creturn","type":"ParasiticCapacitor","pins":["pd_ref","0"],"params":{"farad":p["return_f"]}}),
        json!({"ref":"PD.Cscope","type":"ParasiticCapacitor","pins":["pd_ref","guard"],"params":{"farad":p["scope_return_f"]}}),
        json!({"ref":"PD.leak","type":"Resistor","pins":["pd_ref","0"],"params":{"ohm":1e9}})
    ]);
    Ok(())
}
