//! Compactar um `.vhdx` pela API de discos virtuais do Windows, a mesma que o `Optimize-VHD` e o `diskpart` usam. Ela aceita a própria conta
//! dona do arquivo: não precisa de administrador nem do Hyper-V (decisão 0022). Nada é montado, e o conteúdo não muda.

use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SHARING_VIOLATION};
use windows_sys::Win32::Storage::Vhd::{
    COMPACT_VIRTUAL_DISK_FLAG_NONE, CompactVirtualDisk, OPEN_VIRTUAL_DISK_FLAG_NONE, OpenVirtualDisk,
    VIRTUAL_DISK_ACCESS_METAOPS, VIRTUAL_STORAGE_TYPE, VIRTUAL_STORAGE_TYPE_DEVICE_VHDX,
    VIRTUAL_STORAGE_TYPE_VENDOR_MICROSOFT,
};

/// `false` se o arquivo ainda está em uso. Só volta quando termina.
#[allow(unsafe_code)]
pub fn compact(path: &Path) -> Result<bool, String> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let kind = VIRTUAL_STORAGE_TYPE {
        DeviceId: VIRTUAL_STORAGE_TYPE_DEVICE_VHDX,
        VendorId: VIRTUAL_STORAGE_TYPE_VENDOR_MICROSOFT,
    };
    let mut disk = null_mut();
    // SAFETY: "kind" e "wide", que termina em zero, vivem até a chamada voltar; sem parâmetros extras, o ponteiro nulo é o esperado
    let opened = unsafe {
        OpenVirtualDisk(
            &kind,
            wide.as_ptr(),
            VIRTUAL_DISK_ACCESS_METAOPS,
            OPEN_VIRTUAL_DISK_FLAG_NONE,
            null(),
            &mut disk,
        )
    };
    let failed = |code: u32| std::io::Error::from_raw_os_error(code as i32).to_string();
    match opened {
        0 => {}
        ERROR_SHARING_VIOLATION => return Ok(false),
        code => return Err(failed(code)),
    }
    // SAFETY: "disk" está aberto com a permissão que a função pede; sem OVERLAPPED, ela só volta ao terminar
    let done = unsafe { CompactVirtualDisk(disk, COMPACT_VIRTUAL_DISK_FLAG_NONE, null(), null()) };
    // SAFETY: "disk" é nosso e ainda está aberto
    unsafe { CloseHandle(disk) };
    if done == 0 { Ok(true) } else { Err(failed(done)) }
}

/// Com um disco de verdade, feito, usado e solto pelo `diskpart`. Exige administrador, que a conta do CI é; sem ele, não há como montar.
#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    /// Cria o disco, grava 300 MB, apaga ou zera e desmonta; depois, lê o que ficou.
    const SCRIPT: &str = r#"param($Disk, $Step)
$ErrorActionPreference = 'Stop'
if ($Step -ne 'ler') {
    "create vdisk file=`"$Disk`" maximum=1024 type=expandable" | Set-Content "$Disk.txt"
    $out = diskpart /s "$Disk.txt"; if ($LASTEXITCODE) { throw "$out" }
}
$image = Mount-DiskImage $Disk -NoDriveLetter -PassThru
if ($Step -ne 'ler') {
    $part = $image | Get-DiskImage | Get-Disk | Initialize-Disk -PartitionStyle GPT -PassThru | New-Partition -UseMaximumSize
    $part | Format-Volume -FileSystem NTFS | Out-Null
}
$root = (Get-DiskImage $Disk | Get-Disk | Get-Partition | Get-Volume | Where-Object FileSystem -eq 'NTFS').Path
function Save([byte[]]$Bytes, $Mode) {
    $file = [IO.FileStream]::new("${root}grande.bin", $Mode, 'Write', 'None', 1MB, 'WriteThrough')
    $file.Write($Bytes, 0, $Bytes.Length); $file.Flush($true); $file.Dispose()
}
if ($Step -eq 'ler') { [IO.File]::ReadAllText("${root}fica.txt") } else {
    $bytes = [byte[]]::new(300MB); [Random]::new(1).NextBytes($bytes)
    [IO.File]::WriteAllText("${root}fica.txt", 'continua aqui')
    Save $bytes 'CreateNew'
    # Zerado, ou apagado com aviso ao disco: é o que o Linux faz com o "discard"
    if ($Step -eq 'zerar') { Save ([byte[]]::new(300MB)) 'Open' } else { [IO.File]::Delete("${root}grande.bin"); Write-VolumeCache -Path $root }
    if ($Step -eq 'apagar') { Optimize-Volume -Path $root -ReTrim }
}
Dismount-DiskImage $Disk | Out-Null
"#;

    #[test]
    fn disco_de_verdade_diminui_e_os_arquivos_continuam() {
        let folder = std::env::temp_dir().join(format!("workmode-disco-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let script = folder.join("prova.ps1");
        std::fs::write(&script, SCRIPT).unwrap();
        let mut seen = vec![];
        for kind in ["zerar", "apagar"] {
            let disk = folder.join(format!("{kind}.vhdx"));
            let step = |name: &str| {
                let mut command = Command::new("powershell.exe");
                command.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(&script).arg(&disk).arg(name);
                let output = command.output().unwrap();
                assert!(output.status.success(), "{name}: {}", String::from_utf8_lossy(&output.stderr));
                String::from_utf8_lossy(&output.stdout).into_owned()
            };
            step(kind);
            let size = || std::fs::metadata(&disk).unwrap().len() / 1024 / 1024;
            let before = size();
            // Aberto por outro programa, sem compartilhar, como a VM do WSL faz
            {
                use std::os::windows::fs::OpenOptionsExt;
                let _held = std::fs::File::options().read(true).write(true).share_mode(0).open(&disk).unwrap();
                assert_eq!(compact(&disk), Ok(false));
            }
            assert_eq!(compact(&disk), Ok(true));
            seen.push((kind, before, size(), step("ler").contains("continua aqui")));
        }
        assert!(compact(&folder.join("nao-existe.vhdx")).is_err());
        std::fs::remove_dir_all(&folder).ok();
        println!("antes e depois, em MB: {seen:?}");
        assert!(seen.iter().all(|(_, before, after, kept)| *before > 300 && *after < before / 2 && *kept), "{seen:?}");
    }
}
