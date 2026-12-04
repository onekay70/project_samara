//! Template modul siap-pakai (Fasa H) untuk Wizard.

use serde_json::{json, Value};

use super::module_registry::{validate_spec, ModuleJsonSpec};

#[derive(Debug, Clone)]
pub struct ModulePreset {
    pub id: &'static str,
    pub tajuk: &'static str,
    pub ringkas: &'static str,
    pub spec: Value,
}

/// Senarai preset rasmi (kod boleh ditukar sebelum cipta).
pub fn all_presets() -> Vec<ModulePreset> {
    vec![
        ModulePreset {
            id: "aduan_ringkas",
            tajuk: "Aduan Ringkas",
            ringkas: "Aduan awam/jabatan dengan lokasi geo + workflow status.",
            spec: json!({
                "kod": "aduan_ringkas",
                "nama": "Aduan Ringkas",
                "keterangan": "Rekod aduan dengan negeri/bandar dan status.",
                "menu_icon": "📣",
                "menu_group": "operasi",
                "roles": ["PEGAWAI", "SUPER_ADMIN"],
                "sort_order": 210,
                "fields": [
                    { "name": "tajuk", "type": "text", "required": true, "searchable": true },
                    { "name": "perihal", "type": "textarea", "required": true, "searchable": true },
                    { "name": "nama_pengadu", "type": "text", "required": false, "searchable": true },
                    { "name": "negeri_kod", "type": "lookup", "required": true, "lookup": "negeri" },
                    { "name": "bandar_kod", "type": "lookup", "required": false, "lookup": "bandar", "lookup_parent": "negeri_kod" },
                    { "name": "status", "type": "select", "required": true, "searchable": true,
                      "options": ["BARU", "DALAM_PROSES", "SELESAI", "BATAL"] }
                ],
                "workflow": {
                    "field": "status",
                    "initial": "BARU",
                    "transitions": [
                        { "from": "BARU", "to": ["DALAM_PROSES", "BATAL"] },
                        { "from": "DALAM_PROSES", "to": ["SELESAI", "BATAL"] },
                        { "from": "SELESAI", "to": [] },
                        { "from": "BATAL", "to": [] }
                    ]
                }
            }),
        },
        ModulePreset {
            id: "permohonan",
            tajuk: "Permohonan",
            ringkas: "Permohonan rasmi dengan tarikh, tujuan dan kelulusan.",
            spec: json!({
                "kod": "permohonan",
                "nama": "Permohonan",
                "keterangan": "Permohonan jabatan / staf dengan workflow kelulusan.",
                "menu_icon": "📝",
                "menu_group": "operasi",
                "roles": ["PEGAWAI", "SUPER_ADMIN"],
                "sort_order": 220,
                "fields": [
                    { "name": "tajuk", "type": "text", "required": true, "searchable": true },
                    { "name": "pemohon", "type": "text", "required": true, "searchable": true },
                    { "name": "tujuan", "type": "textarea", "required": true, "searchable": true },
                    { "name": "tarikh_mohon", "type": "date", "required": true, "searchable": false },
                    { "name": "rujukan_luaran", "type": "text", "required": false, "searchable": true },
                    { "name": "status", "type": "select", "required": true, "searchable": true,
                      "options": ["BARU", "DISEMAK", "DILULUSKAN", "DITOLAK"] }
                ],
                "workflow": {
                    "field": "status",
                    "initial": "BARU",
                    "transitions": [
                        { "from": "BARU", "to": ["DISEMAK", "DITOLAK"] },
                        { "from": "DISEMAK", "to": ["DILULUSKAN", "DITOLAK"] },
                        { "from": "DILULUSKAN", "to": [] },
                        { "from": "DITOLAK", "to": [] }
                    ]
                }
            }),
        },
        ModulePreset {
            id: "inventori_ringan",
            tajuk: "Inventori Ringan",
            ringkas: "Daftar aset ringkas: kod, kuantiti, lokasi geo.",
            spec: json!({
                "kod": "inventori_ringan",
                "nama": "Inventori Ringan",
                "keterangan": "Inventori aset jabatan (tanpa pinjaman).",
                "menu_icon": "📦",
                "menu_group": "aset",
                "roles": ["PEGAWAI", "SUPER_ADMIN"],
                "sort_order": 230,
                "fields": [
                    { "name": "kod_aset", "type": "text", "required": true, "searchable": true },
                    { "name": "nama", "type": "text", "required": true, "searchable": true },
                    { "name": "kuantiti", "type": "integer", "required": true, "searchable": false },
                    { "name": "lokasi", "type": "text", "required": false, "searchable": true },
                    { "name": "negeri_kod", "type": "lookup", "required": false, "lookup": "negeri" },
                    { "name": "catatan", "type": "textarea", "required": false, "searchable": true },
                    { "name": "status", "type": "select", "required": true, "searchable": true,
                      "options": ["AKTIF", "ROSAK", "LUPUS"] }
                ],
                "workflow": {
                    "field": "status",
                    "initial": "AKTIF",
                    "transitions": [
                        { "from": "AKTIF", "to": ["ROSAK", "LUPUS"] },
                        { "from": "ROSAK", "to": ["AKTIF", "LUPUS"] },
                        { "from": "LUPUS", "to": [] }
                    ]
                }
            }),
        },
    ]
}

pub fn list_json() -> Value {
    let items: Vec<Value> = all_presets()
        .into_iter()
        .map(|p| {
            json!({
                "id": p.id,
                "tajuk": p.tajuk,
                "ringkas": p.ringkas,
                "spec": p.spec,
            })
        })
        .collect();
    json!({ "presets": items })
}

pub fn get_validated(id: &str) -> Result<ModuleJsonSpec, String> {
    let p = all_presets()
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("Preset `{id}` tidak dijumpai"))?;
    let raw: ModuleJsonSpec = serde_json::from_value(p.spec)
        .map_err(|e| format!("Preset rosak: {e}"))?;
    validate_spec(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semua_preset_sah() {
        for p in all_presets() {
            get_validated(p.id).unwrap_or_else(|e| panic!("{}: {e}", p.id));
        }
    }
}
