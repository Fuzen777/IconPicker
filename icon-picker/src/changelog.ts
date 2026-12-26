import { parseChangelog, releasesBetween, releasesUpTo, type ChangelogRelease } from "@fuzen/ui/core"
import changelog from "../../CHANGELOG.md?raw"

const releases = parseChangelog(changelog)

/** Every release up to this version, the newest first. */
export const releasesOf = (version: string): ChangelogRelease[] => releasesUpTo(releases, version)

/** What changed since the version updated from. Empty when nothing worth telling did. */
export const changesSince = (updatedFrom: string | null, version: string): ChangelogRelease[] =>
  releasesBetween(releases, updatedFrom, version)
