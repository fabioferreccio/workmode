# shellcheck shell=bash
# Liga o systemd em /etc/wsl.conf. Depende de: nada. Administrador: sim.
check_wsl_conf() {
  local value
  value=$(awk -F= '/^[ \t]*\[/{s=$0} s ~ /\[boot\]/ && $1 ~ /^[ \t]*systemd[ \t]*$/{gsub(/[ \t]/,"",$2); print $2}' /etc/wsl.conf 2>/dev/null)
  case $value in
    true) ok "systemd ativo no arquivo" ;;
    '') missing "falta systemd=true em /etc/wsl.conf" ;;
    *) diverge "systemd=$value em /etc/wsl.conf" ;;
  esac
}
write_wsl_conf() {
  new_tmp
  python3 -IB "$ROOT/lib/textconf.py" ini /etc/wsl.conf boot systemd true > "$TMP/new"
  replace_root_file /etc/wsl.conf "$TMP/new"
}
apply_wsl_conf() {
  change "definir systemd=true em /etc/wsl.conf" write_wsl_conf
  say "    Para valer: feche o que estiver aberto no WSL e rode 'wsl --shutdown' no Windows"
}
