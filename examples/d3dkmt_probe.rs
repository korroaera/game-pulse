//! Sonde : interroge Windows (D3DKMT, la même interface que le Gestionnaire des tâches) pour
//! chaque carte graphique : température, fréquences, ventilateur, puissance.
//!
//! Lancer : cargo run --release --example d3dkmt_probe

use std::ffi::c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AdapterInfo {
    handle: u32,
    luid_low: u32,
    luid_high: i32,
    sources: u32,
    present_move: i32,
}

#[repr(C)]
struct EnumAdapters2 {
    count: u32,
    adapters: *mut AdapterInfo,
}

#[repr(C)]
struct QueryAdapterInfo {
    handle: u32,
    kind: u32,
    data: *mut c_void,
    size: u32,
}

#[repr(C)]
struct CloseAdapter {
    handle: u32,
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn D3DKMTEnumAdapters2(args: *mut EnumAdapters2) -> i32;
    fn D3DKMTQueryAdapterInfo(args: *const QueryAdapterInfo) -> i32;
    fn D3DKMTCloseAdapter(args: *const CloseAdapter) -> i32;
}

fn query(handle: u32, kind: u32, buffer: &mut [u64]) -> i32 {
    let args = QueryAdapterInfo {
        handle,
        kind,
        data: buffer.as_mut_ptr().cast(),
        size: (buffer.len() * 8) as u32,
    };
    // SAFETY : le tampon est valide et sa taille est annoncée.
    unsafe { D3DKMTQueryAdapterInfo(&args) }
}

fn main() {
    let mut args = EnumAdapters2 {
        count: 0,
        adapters: std::ptr::null_mut(),
    };
    // SAFETY : premier appel pour connaître le nombre de cartes.
    let status = unsafe { D3DKMTEnumAdapters2(&mut args) };
    println!(
        "D3DKMTEnumAdapters2 : statut {status:#x}, {} carte(s)",
        args.count
    );
    let mut list = vec![AdapterInfo::default(); args.count as usize];
    args.adapters = list.as_mut_ptr();
    // SAFETY : le tableau a la taille annoncée.
    let status = unsafe { D3DKMTEnumAdapters2(&mut args) };
    println!("  2e appel : statut {status:#x}, {} carte(s)", args.count);
    for adapter in list.iter().take(args.count as usize) {
        println!(
            "\ncarte handle={} luid=0x{:08x}_0x{:08x}",
            adapter.handle, adapter.luid_high as u32, adapter.luid_low
        );
        // ADAPTERPERFDATA (62) : entrée = PhysicalAdapterIndex (u32 au début).
        let mut perf = [0u64; 8];
        perf[0] = 0;
        let status = query(adapter.handle, 62, &mut perf);
        println!("  ADAPTERPERFDATA (62) statut {status:#x}");
        if status == 0 {
            let raw: Vec<u64> = perf.to_vec();
            println!("    brut : {raw:x?}");
            let memory_hz = perf[1];
            let max_memory_hz = perf[2];
            let max_memory_oc = perf[3];
            let bandwidth = perf[4];
            let pcie = perf[5];
            // Après les 5 champs de 64 bits : FanRPM, Power, Temperature (3 x u32), PowerStateOverride (u8).
            let tail = perf[6];
            let tail2 = perf[7];
            let fan_rpm = (tail & 0xffff_ffff) as u32;
            let power = (tail >> 32) as u32;
            let temperature = (tail2 & 0xffff_ffff) as u32;
            println!(
                "    memoire {} MHz (max {} / OC {}), bande passante {} Mo/s, PCIe {} Mo/s",
                memory_hz / 1_000_000,
                max_memory_hz / 1_000_000,
                max_memory_oc / 1_000_000,
                bandwidth / 1_000_000,
                pcie / 1_000_000
            );
            println!(
                "    ventilateur {fan_rpm} tr/min, puissance (brut) {power}, temperature (brut) {temperature} = {:.1} C",
                temperature as f64 / 10.0
            );
        }
        // ADAPTERPERFDATA_CAPS (63)
        let mut caps = [0u64; 5];
        let status = query(adapter.handle, 63, &mut caps);
        println!("  ADAPTERPERFDATA_CAPS (63) statut {status:#x}");
        if status == 0 {
            println!("    brut : {:x?}", caps.to_vec());
        }
        // NODEPERFDATA (61) : entrée = NodeOrdinal (u32), PhysicalAdapterIndex (u32).
        for node in 0..4u32 {
            let mut data = [0u64; 7];
            data[0] = node as u64; // NodeOrdinal = node, PhysicalAdapterIndex = 0
            let status = query(adapter.handle, 61, &mut data);
            if status == 0 {
                println!(
                    "  NODEPERFDATA noeud {node} : frequence {} MHz (max {} / OC {}), tension {} mV",
                    data[1] / 1_000_000,
                    data[2] / 1_000_000,
                    data[3] / 1_000_000,
                    data[4] & 0xffff_ffff
                );
            } else {
                println!("  NODEPERFDATA noeud {node} : statut {status:#x}");
            }
        }
        let close = CloseAdapter {
            handle: adapter.handle,
        };
        // SAFETY : la carte a été ouverte par l'énumération.
        unsafe {
            D3DKMTCloseAdapter(&close);
        }
    }
}
