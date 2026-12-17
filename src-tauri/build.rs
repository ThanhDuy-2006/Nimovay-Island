use std::collections::hash_map::RandomState;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::hash::BuildHasher as _;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn env_var_trimmed(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn parse_env_file_map(raw: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            let val = v.trim().trim_matches('"').trim_matches('\'').trim();
            if !key.is_empty() && !val.is_empty() {
                map.insert(key.to_string(), val.to_string());
            }
        }
    }
    map
}

fn fill_env_field(dst: &mut String, map: &HashMap<String, String>, primary: &str, legacy: &str) {
    if dst.is_empty() {
        if let Some(v) = map.get(primary).or_else(|| map.get(legacy)) {
            *dst = v.clone();
        }
    }
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256_parts(parts: &[&[u8]]) -> [u8; 32] {
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let total_len: usize = parts.iter().map(|p| p.len()).sum();
    let mut msg = Vec::with_capacity(total_len + 72);
    for p in parts {
        msg.extend_from_slice(p);
    }
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((total_len as u64).wrapping_mul(8)).to_be_bytes());

    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }

    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut k0 = [0u8; 64];
    if key.len() > 64 {
        let hk = sha256_parts(&[key]);
        k0[..32].copy_from_slice(&hk);
    } else {
        k0[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0u8; 64];
    let mut opad = [0u8; 64];
    for i in 0..64 {
        ipad[i] = k0[i] ^ 0x36;
        opad[i] = k0[i] ^ 0x5c;
    }
    let mut inner_parts: Vec<&[u8]> = Vec::with_capacity(parts.len() + 1);
    inner_parts.push(&ipad);
    inner_parts.extend_from_slice(parts);
    let inner = sha256_parts(&inner_parts);
    sha256_parts(&[&opad, &inner])
}

fn fill_build_random(counter: &mut u64, dst: &mut [u8]) {
    let now_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
        .to_be_bytes();
    let pid = std::process::id().to_be_bytes();
    let mut off = 0usize;
    while off < dst.len() {
        *counter = counter.wrapping_add(1);
        let rs1 = RandomState::new().hash_one(*counter).to_be_bytes();
        let rs2 = RandomState::new().hash_one(&dst[..off]).to_be_bytes();
        let ctr = counter.to_be_bytes();
        let block = sha256_parts(&[
            b"nimovay.build.rng.v1",
            &now_nanos,
            &pid,
            &rs1,
            &rs2,
            &ctr,
        ]);
        let take = (dst.len() - off).min(32);
        dst[off..off + take].copy_from_slice(&block[..take]);
        off += take;
    }
}

fn seal_vault_slot(
    master: &[u8; 32],
    salt: &[u8; 16],
    slot_id: u8,
    plaintext: &[u8],
    counter: &mut u64,
) -> ([u8; 16], Vec<u8>, [u8; 32]) {
    if plaintext.is_empty() {
        return ([0u8; 16], Vec::new(), [0u8; 32]);
    }
    assert!(plaintext.len() <= u16::MAX as usize, "Vault payload too large");

    let blocks = ((plaintext.len() + 2 + 63) / 64).max(3);
    let padded_len = blocks * 64;
    let mut buf = vec![0u8; padded_len];
    let len_bytes = (plaintext.len() as u16).to_be_bytes();
    buf[0] = len_bytes[0];
    buf[1] = len_bytes[1];
    buf[2..2 + plaintext.len()].copy_from_slice(plaintext);
    fill_build_random(counter, &mut buf[2 + plaintext.len()..]);

    let mut nonce = [0u8; 16];
    fill_build_random(counter, &mut nonce);

    let slot_arr = [slot_id];
    let enc_key = sha256_parts(&[b"nimovay.oauth.vault.v1.enc", master, salt, &slot_arr]);
    let mac_key = sha256_parts(&[b"nimovay.oauth.vault.v1.mac", master, salt, &slot_arr]);

    for (idx, chunk) in buf.chunks_mut(32).enumerate() {
        let ctr = (idx as u32).to_be_bytes();
        let ks = sha256_parts(&[&enc_key, &nonce, &ctr]);
        for (b, k) in chunk.iter_mut().zip(ks.iter()) {
            *b ^= *k;
        }
    }

    let tag = hmac_sha256(&mac_key, &[&slot_arr, &nonce, &buf]);
    (nonce, buf, tag)
}

fn fmt_byte_array(bytes: &[u8]) -> String {
    let mut s = String::from("[");
    for (i, b) in bytes.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        let _ = write!(&mut s, "0x{:02x}", b);
    }
    s.push(']');
    s
}

fn write_embedded_vault_rs(cid: &str, csec: &str) -> bool {
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR is not set"));
    let vault_path = out_dir.join("embedded_vault.rs");

    let vault_present = !cid.is_empty() && !csec.is_empty();
    let mut rng_counter = 0u64;
    let mut salt = [0u8; 16];
    let mut share0 = [0u8; 32];
    let mut share1 = [0u8; 32];
    let mut share2 = [0u8; 32];
    let mut share3 = [0u8; 32];

    let (cid_nonce, cid_ct, cid_tag, csec_nonce, csec_ct, csec_tag) = if vault_present {
        let mut master = [0u8; 32];
        fill_build_random(&mut rng_counter, &mut master);
        fill_build_random(&mut rng_counter, &mut salt);
        fill_build_random(&mut rng_counter, &mut share0);
        fill_build_random(&mut rng_counter, &mut share1);
        fill_build_random(&mut rng_counter, &mut share2);
        for i in 0..32 {
            share3[i] = master[i] ^ share0[i] ^ share1[i] ^ share2[i];
        }
        let (cn, cct, ctg) = seal_vault_slot(&master, &salt, 1, cid.as_bytes(), &mut rng_counter);
        let (sn, sct, stg) = seal_vault_slot(&master, &salt, 2, csec.as_bytes(), &mut rng_counter);
        (cn, cct, ctg, sn, sct, stg)
    } else {
        (
            [0u8; 16],
            Vec::new(),
            [0u8; 32],
            [0u8; 16],
            Vec::new(),
            [0u8; 32],
        )
    };

    let code = format!(
        "#[allow(dead_code)]\nmod embedded_vault {{\n\
         \x20   pub const VAULT_PRESENT: bool = {vault_present};\n\
         \x20   pub const VAULT_SALT: [u8; 16] = {salt_lit};\n\
         \x20   pub const VAULT_SHARE_0: [u8; 32] = {s0};\n\
         \x20   pub const VAULT_SHARE_1: [u8; 32] = {s1};\n\
         \x20   pub const VAULT_SHARE_2: [u8; 32] = {s2};\n\
         \x20   pub const VAULT_SHARE_3: [u8; 32] = {s3};\n\
         \x20   pub const GOOGLE_CID_NONCE: [u8; 16] = {cn};\n\
         \x20   pub const GOOGLE_CID_CT: &[u8] = &{cct};\n\
         \x20   pub const GOOGLE_CID_TAG: [u8; 32] = {ctg};\n\
         \x20   pub const GOOGLE_CSEC_NONCE: [u8; 16] = {sn};\n\
         \x20   pub const GOOGLE_CSEC_CT: &[u8] = &{sct};\n\
         \x20   pub const GOOGLE_CSEC_TAG: [u8; 32] = {stg};\n\
         }}\n",
        vault_present = vault_present,
        salt_lit = fmt_byte_array(&salt),
        s0 = fmt_byte_array(&share0),
        s1 = fmt_byte_array(&share1),
        s2 = fmt_byte_array(&share2),
        s3 = fmt_byte_array(&share3),
        cn = fmt_byte_array(&cid_nonce),
        cct = fmt_byte_array(&cid_ct),
        ctg = fmt_byte_array(&cid_tag),
        sn = fmt_byte_array(&csec_nonce),
        sct = fmt_byte_array(&csec_ct),
        stg = fmt_byte_array(&csec_tag),
    );
    std::fs::write(&vault_path, code).expect("Failed to write embedded_vault.rs");
    vault_present
}

fn load_local_env_creds() {
    for key in [
        "NIMOVAY_GOOGLE_CLIENT_ID",
        "ISLAND_GOOGLE_CLIENT_ID",
        "NIMOVAY_GOOGLE_CLIENT_SECRET",
        "ISLAND_GOOGLE_CLIENT_SECRET",
        "NIMOVAY_UPDATE_PUBLIC_KEY",
        "NIMOVAY_ALLOW_LOCAL_ENV",
        "NIMOVAY_BUILD_CHANNEL",
        "NIMOVAY_SKIP_LOCAL_ENV",
        "ISLAND_SKIP_LOCAL_ENV",
    ] {
        println!("cargo:rerun-if-env-changed={}", key);
    }

    if let Some(upd_pub) = env_var_trimmed("NIMOVAY_UPDATE_PUBLIC_KEY") {
        println!("cargo:rustc-env=NIMOVAY_UPDATE_PUBLIC_KEY={}", upd_pub);
    }

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default();
    let root = PathBuf::from(&manifest_dir)
        .parent()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from(&manifest_dir));

    let skip_local_env = std::env::var("ISLAND_SKIP_LOCAL_ENV").as_deref() == Ok("1")
        || std::env::var("NIMOVAY_SKIP_LOCAL_ENV").as_deref() == Ok("1")
        || std::env::var("NIMOVAY_BUILD_CHANNEL").as_deref() == Ok("public");
    // Fail-closed: never embed .env / .env.local secrets unless explicitly opted in.
    let allow_local_env =
        !skip_local_env && std::env::var("NIMOVAY_ALLOW_LOCAL_ENV").as_deref() == Ok("1");

    let mut cid = if !skip_local_env {
        env_var_trimmed("NIMOVAY_GOOGLE_CLIENT_ID")
            .or_else(|| env_var_trimmed("ISLAND_GOOGLE_CLIENT_ID"))
            .unwrap_or_default()
    } else {
        String::new()
    };
    let mut csec = if !skip_local_env {
        env_var_trimmed("NIMOVAY_GOOGLE_CLIENT_SECRET")
            .or_else(|| env_var_trimmed("ISLAND_GOOGLE_CLIENT_SECRET"))
            .unwrap_or_default()
    } else {
        String::new()
    };

    for name in [".env.local", ".env"] {
        let p = root.join(name);
        println!("cargo:rerun-if-changed={}", p.display());
        if !allow_local_env {
            continue;
        }
        if let Ok(raw) = std::fs::read_to_string(&p) {
            let map = parse_env_file_map(&raw);
            fill_env_field(&mut cid, &map, "NIMOVAY_GOOGLE_CLIENT_ID", "ISLAND_GOOGLE_CLIENT_ID");
            fill_env_field(&mut csec, &map, "NIMOVAY_GOOGLE_CLIENT_SECRET", "ISLAND_GOOGLE_CLIENT_SECRET");
        }
    }

    let vault_present = write_embedded_vault_rs(&cid, &csec);
    let build_channel = if vault_present { "personal" } else { "public" };
    println!("cargo:rustc-env=NIMOVAY_BUILD_CHANNEL={}", build_channel);
}

fn build_taskbar_tap_dll() {
    let manifest_dir = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is not set"),
    );
    let native_dir = manifest_dir.join("native").join("taskbar_glass");
    let tap_cpp = native_dir.join("tap.cpp");
    let tap_def = native_dir.join("tap.def");
    let build_ps1 = native_dir.join("build.ps1");
    let out_dir = manifest_dir.join("resources");
    let out_dll = out_dir.join("island-taskbar-tap.dll");

    println!("cargo:rerun-if-changed=native/taskbar_glass/tap.cpp");
    println!("cargo:rerun-if-changed=native/taskbar_glass/tap.def");
    println!("cargo:rerun-if-changed=native/taskbar_glass/build.ps1");
    println!("cargo:rerun-if-changed=resources/island-taskbar-tap.dll");

    let needs_build = match std::fs::metadata(&out_dll).and_then(|m| m.modified()) {
        Ok(dll_mtime)
            if std::fs::metadata(&out_dll)
                .map(|m| m.len() >= 1024)
                .unwrap_or(false) =>
        {
            [&tap_cpp, &tap_def, &build_ps1].iter().any(|input| {
                std::fs::metadata(input)
                    .and_then(|m| m.modified())
                    .map(|in_mtime| in_mtime > dll_mtime)
                    .unwrap_or(true)
            })
        }
        _ => true,
    };

    if needs_build {
        let output = std::process::Command::new("powershell")
            .arg("-NoProfile")
            .arg("-ExecutionPolicy")
            .arg("Bypass")
            .arg("-File")
            .arg(&build_ps1)
            .arg("-OutDir")
            .arg(&out_dir)
            .output()
            .unwrap_or_else(|e| panic!("Failed to launch powershell for Taskbar TAP build: {e}"));

        if !output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            panic!(
                "Taskbar TAP native build failed ({}):\nstdout:\n{}\nstderr:\n{}",
                output.status, stdout, stderr
            );
        }
    }

    if !out_dll.is_file() {
        panic!(
            "Expected Taskbar TAP DLL was not produced at {}",
            out_dll.display()
        );
    }
}

fn main() {
    load_local_env_creds();
    build_taskbar_tap_dll();
    tauri_build::build()
}
