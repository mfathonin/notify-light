# Inspect exact members and stream only regular files into private, fixed paths.
# The release is signed before extraction; the preview raw TAR is size-bounded.
extract_archive() (
    unset TAR_OPTIONS
    export LC_ALL=C
    package_path=$1
    compression=$2
    archive_members=$(tar -t${compression}f "$package_path") || die "cannot list archive"
    members=$(printf '%s\n' "$archive_members" | LC_ALL=C sort)
    expected_members=$(printf '%s\n' BUILD.json LICENSE notify-light)
    [ "$members" = "$expected_members" ] || die "unexpected archive members"
    listing=$(tar -tv${compression}f "$package_path") || die "cannot inspect archive"
    printf '%s\n' "$listing" | awk 'substr($0,1,1) != "-" { exit 1 } END { if (NR != 3) exit 1 }' ||
        die "archive entries must be regular files"
    mkdir "$work/extracted"
    for member in BUILD.json LICENSE notify-light; do
        tar -xO${compression}f "$package_path" "$member" > "$work/extracted/$member" || die "extraction failed"
        [ -s "$work/extracted/$member" ] || die "empty archive member: $member"
    done
    chmod 0755 "$work/extracted/notify-light"
)
