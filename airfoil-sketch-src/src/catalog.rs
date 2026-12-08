//! The bundled named profiles.
//!
//! NACA 4- and 5-digit profiles are generated from their equations, not stored.
//! The profiles here have no closed-form definition, so their public coordinate
//! tables are embedded in the component.

/// (normalized key, display name, coordinate file contents)
pub const CATALOG: &[(&str, &str, &str)] = &[
    ("MH30", "MH 30", include_str!("../data/mh30.dat")),
    ("MH32", "MH 32", include_str!("../data/mh32.dat")),
    ("MH33", "MH 33", include_str!("../data/mh33.dat")),
    ("MH43", "MH 43", include_str!("../data/mh43.dat")),
    ("MH45", "MH 45", include_str!("../data/mh45.dat")),
    ("MH60", "MH 60", include_str!("../data/mh60.dat")),
    ("RG15", "RG 15", include_str!("../data/rg15.dat")),
    ("RG14", "RG 14", include_str!("../data/rg14.dat")),
    ("RG12", "RG 12", include_str!("../data/rg12.dat")),
    ("SD7037", "SD7037", include_str!("../data/sd7037.dat")),
    ("S1223", "S1223", include_str!("../data/s1223.dat")),
    ("E387", "E387", include_str!("../data/e387.dat")),
    ("FX63137", "FX 63-137", include_str!("../data/fx63137.dat")),
    ("CLARKY", "Clark Y", include_str!("../data/clarky.dat")),
];

/// Strip punctuation, spaces and case so "RG-15", "rg 15" and "RG15" are one key.
pub fn normalize(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// A bundled profile, by its display name.
pub fn lookup(name: &str) -> Option<(&'static str, &'static str)> {
    let key = normalize(name);
    CATALOG
        .iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, display, data)| (*display, *data))
}

/// The display names, for error messages and the dialog.
pub fn display_names() -> Vec<&'static str> {
    CATALOG.iter().map(|(_, display, _)| *display).collect()
}
