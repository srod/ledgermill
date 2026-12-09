# Keep the error lines of bean-check's output, with the directories dropped from the file name.
# An error line is `PATH:LINE: message`, flush left (the copy of an entry printed under an error is
# indented). PATH may hold spaces and colons, and the message may hold `:N: ` too, so the location
# ends at the FIRST `:digits: `: a message is free text, a path is unlikely to look like a location.
# A line `<...` (an error with no file) is kept as it is.
# Used by show-tags.sh and show-duplicates.sh.
!/^[[:space:]]/ && match($0, /:[0-9]+: /) && RSTART > 1 {
  path = substr($0, 1, RSTART - 1)
  sub(/^.*\//, "", path)
  print path substr($0, RSTART)
  next
}
/^</ { sub(/[^ :]*\//, ""); print }
