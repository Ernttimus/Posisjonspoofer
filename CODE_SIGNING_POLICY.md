# Code signing policy

**Status:** releases are not signed yet. We plan to use free code signing provided by [SignPath.io](https://signpath.io), with a certificate by [SignPath Foundation](https://signpath.org), if the project is accepted. This page describes how signing will work.

## Roles

- Author, committer and reviewer: [Ernttimus](https://github.com/Ernttimus)
- Approver: [Ernttimus](https://github.com/Ernttimus)

Changes from other people are reviewed before they are merged. Every release is approved by hand before it is signed.

## What gets signed

- Only `Posisjonspoofer.exe`, built from this repository by [GitHub Actions](.github/workflows/build.yml).
- `adb.exe` and its two DLL files in the zip file come unmodified from Google's SDK Platform-Tools. They are not signed by this project.

## Privacy

The program has no accounts, analytics or advertising. It contacts these services only to do what the user asks for:

| Service | When | What is sent |
|---|---|---|
| OpenStreetMap and Esri | The map is shown | The map area being viewed |
| OpenStreetMap Nominatim | The user searches for a place | The search text and the approximate map area |
| GitHub (DeveloperDiskImage) | An iPhone is prepared for the first time | A plain file download |
| Apple | An iPhone is prepared for the first time, or after it restarts | The hardware ID (ECID) and chip details of the iPhone, which Apple needs to approve the developer image |

All of these services also see the IP address of the PC, as with any internet connection. Privacy policies: [OpenStreetMap](https://osmfoundation.org/wiki/Privacy_Policy), [Esri](https://www.esri.com/en-us/privacy/overview), [GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement), [Apple](https://www.apple.com/legal/privacy/).

The remote control is off until the user turns it on, and works only on the local network.

## Report a problem

Open an [issue](https://github.com/Ernttimus/Posisjonspoofer/issues) if a signed file looks wrong or breaks this policy.
