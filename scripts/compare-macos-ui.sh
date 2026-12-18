#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
set -eu

reference_dir=${1:-target/design-qa/reference}
capture_dir=${2:-target/design-qa/capture}
output_dir=${3:-target/design-qa/comparison}

command -v magick >/dev/null 2>&1 || {
    echo 'compare-macos-ui: ImageMagick (magick) is required' >&2
    exit 69
}
[ -d "$reference_dir" ] || {
    echo "compare-macos-ui: reference directory not found: $reference_dir" >&2
    exit 66
}
[ -d "$capture_dir" ] || {
    echo "compare-macos-ui: capture directory not found: $capture_dir" >&2
    exit 66
}

mkdir -p "$output_dir"
# The previous run's heatmap cannot stand in for one compare failed to write.
scratch=$(mktemp -d "$output_dir/.compare.XXXXXXXX")
trap 'rm -f "$scratch/heatmap.png" && rmdir "$scratch"' EXIT
metrics="$output_dir/metrics.tsv"
: > "$metrics"
printf 'scene\tssim\n' >> "$metrics"

set --
for reference in "$reference_dir"/R*.png; do
    [ -f "$reference" ] || continue
    name=$(basename "$reference")
    scene=${name%.png}
    capture="$capture_dir/$name"
    [ -f "$capture" ] || {
        echo "compare-macos-ui: missing capture: $capture" >&2
        exit 66
    }

    normalized="$output_dir/$scene-normalized.png"
    side_by_side="$output_dir/$scene-side-by-side.png"
    overlay="$output_dir/$scene-overlay.png"
    heatmap="$output_dir/$scene-heatmap.png"
    dimensions=$(magick identify -format '%wx%h' "$reference")
    # Preserve aspect ratio. Native chrome and the taller Logs viewport are
    # intentional differences and must never be disguised by stretching.
    magick "$capture" -resize "$dimensions" -background white -gravity center -extent "$dimensions" "$normalized"
    magick "$reference" "$normalized" +append "$side_by_side"
    magick "$reference" "$normalized" -alpha on -compose blend -define compose:args=50,50 -composite "$overlay"
    # ImageMagick returns 1 for a difference. A valid result still needs
    # a fresh heatmap and a single numeric metric, optionally normalised.
    comparison_rc=0
    LC_ALL=C magick compare -metric SSIM "$reference" "$normalized" "$scratch/heatmap.png" \
        2> "$output_dir/$scene-ssim.txt" || comparison_rc=$?
    if [ "$comparison_rc" -gt 1 ] || [ ! -s "$scratch/heatmap.png" ] ||
        ! ssim=$(LC_ALL=C awk '
            BEGIN {
                number = "[-+]?([0-9]+([.][0-9]*)?|[.][0-9]+)([eE][-+]?[0-9]+)?"
                metric = "^[[:space:]]*" number "([[:space:]]*[(]" number "[)])?[[:space:]]*$"
            }
            NR != 1 || $0 !~ metric { exit 1 }
            { gsub(/[[:space:]]/, ""); print }
            END { if (NR != 1) exit 1 }
        ' "$output_dir/$scene-ssim.txt"); then
        echo "compare-macos-ui: invalid SSIM evidence for $scene" >&2
        exit 1
    fi
    mv "$scratch/heatmap.png" "$heatmap"
    printf '%s\t%s\n' "$scene" "$ssim" >> "$metrics"
    set -- "$@" "$side_by_side"
done

[ "$#" -gt 0 ] || {
    echo 'compare-macos-ui: no R*.png references found' >&2
    exit 66
}

magick montage "$@" -tile 1x -geometry +0+10 "$output_dir/contact-sheet.png"
echo "compare-macos-ui: wrote $output_dir"
