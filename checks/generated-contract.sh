# Generate all declarations of one crate together so local imports contribute
# their real digest. The flake compares each output with its committed file.
set -eu
export XDG_CONFIG_HOME="$configuration"
declarations=""
for declaration in "$roots"/*.ethos; do
  declarations="$declarations «$declaration»"
done
reply="$("$generator/bin/ethos-zero" "Generate.{ [ $declarations ] «$out» }")"
printf '%s\n' "$reply"
case "$reply" in
  Generated.*) ;;
  *) exit 1 ;;
esac
