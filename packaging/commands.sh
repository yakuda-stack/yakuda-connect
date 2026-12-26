#!/bin/sh
set -eu

folder="$1"
program="$2"

mkdir -p "$folder"
for name in help status wivrn-toggle openvr encoder gpu killapps autostart-reset pairing cleanup; do
    rm -f "$folder/yc-$name"
    printf "#!/bin/sh\n# yakuda-connect cli shim\nexec '%s' --cli %s \"\$@\"\n" "$program" "$name" > "$folder/yc-$name"
    chmod 755 "$folder/yc-$name"
    for other in "YC-$name" "Yc-$name" "YC-$(printf '%s' "$name" | tr '[:lower:]' '[:upper:]')"; do
        ln -sf "yc-$name" "$folder/$other"
    done
done
