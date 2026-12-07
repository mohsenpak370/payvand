#!/bin/sh
# Vercel's ignored-build-step check for this repo's two projects.
#
# Exit 0 cancels the build when nothing the app watches has changed since that
# project's last deployment; any other exit builds.
#
# The previous deployment's commit is often missing from Vercel's shallow clone
# — a project is deployed when its app changes, so that commit can sit dozens of
# commits back — and `git diff` against a commit the clone cannot see dies with
# `fatal: bad object`, which failed the deployment before it started. So the one
# missing commit is fetched when the origin allows it, and a previous commit that
# still cannot be read means "build": a build nobody needed is cheap, a
# deployment that fails before it starts is not.
#
# Usage: vercel-ignore.sh <path>...   (paths are relative to the project root,
# which is the directory Vercel runs this in)

set -u

previous="${VERCEL_GIT_PREVIOUS_SHA:-}"
if [ "$#" -eq 0 ]; then
    set -- .
fi

if [ -n "$previous" ] && ! git cat-file -e "$previous^{commit}" 2>/dev/null; then
    GIT_TERMINAL_PROMPT=0 git fetch --quiet --depth=1 origin "$previous" || true
fi

if [ -z "$previous" ] || ! git cat-file -e "$previous^{commit}" 2>/dev/null; then
    echo "vercel-ignore: no comparable previous commit (${previous:-none}); building"
    exit 1
fi

# 0 from `git diff --quiet` means nothing in these paths moved.
git diff --quiet "$previous" HEAD -- "$@"
