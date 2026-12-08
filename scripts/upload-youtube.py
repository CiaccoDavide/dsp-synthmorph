#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.10"
# dependencies = ["google-api-python-client>=2.100", "google-auth-oauthlib>=1.2"]
# ///
"""Upload the showcase videos to YouTube.

Each `<id>.mp4` in the folder goes up with the first line of `<id>.txt` as its title
and the rest as its description (the chapter lines included, so YouTube makes the
chapters). Uploads are logged in `uploaded.json` in the folder; a video already
there is skipped, so the script resumes after a stop or a full daily quota.

    scripts/upload-youtube.py                       # every video but songs, private
    scripts/upload-youtube.py --privacy public --playlist PLxxxx
    scripts/upload-youtube.py --only walnut ivory --dry-run

One-time setup (YouTube Data API v3):
1. In Google Cloud Console, create a project and enable "YouTube Data API v3".
2. Configure the OAuth consent screen (External; add your own Google account as a test user).
3. Create an OAuth client ID of type "Desktop app" and download its JSON to
   ~/.config/synthmorph/youtube-client.json (or pass --secrets PATH).
The first run opens a browser to sign in to the channel; the token is kept in
~/.config/synthmorph/youtube-token.json.

Limits worth knowing:
- An upload costs 1600 quota units and a project gets 10,000 a day: about 6 videos a
  day. The script stops cleanly when the quota runs out; run it again the next day.
- Videos uploaded by an unverified API project are locked to private until the
  project passes Google's audit. Upload as private (the default), then make them
  public in YouTube Studio.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
from pathlib import Path

SCOPES = ["https://www.googleapis.com/auth/youtube"]
CONFIG = Path.home() / ".config" / "synthmorph"
REPO = Path(__file__).resolve().parent.parent
MUSIC = "10"  # YouTube's "Music" category


def order(folder: Path) -> list[str]:
    """Video ids in the engine list's order (as the preset menu), then any others."""
    ids = sorted(p.stem for p in folder.glob("*.mp4"))
    live = REPO / "target" / "release" / "synthmorph_live"
    try:
        engines = subprocess.run([str(live), "--engines"], capture_output=True, text=True, check=True).stdout.split()
    except (OSError, subprocess.CalledProcessError):
        return ids
    return [e for e in engines if e in ids] + [i for i in ids if i not in engines]


def read_text(txt: Path) -> tuple[str, str]:
    lines = txt.read_text(encoding="utf-8").splitlines()
    title = lines[0].strip()
    description = "\n".join(lines[1:]).strip() + "\n"
    problems = []
    if not title:
        problems.append("empty title")
    if len(title) > 100:
        problems.append(f"title is {len(title)} characters (YouTube allows 100)")
    if len(description.encode("utf-8")) > 5000:
        problems.append(f"description is {len(description.encode('utf-8'))} bytes (YouTube allows 5000)")
    if any(c in title + description for c in "<>"):
        problems.append("YouTube refuses < and > in titles and descriptions")
    if problems:
        raise ValueError(f"{txt.name}: " + "; ".join(problems))
    return title, description


def youtube(secrets: Path):
    from google.auth.transport.requests import Request
    from google.oauth2.credentials import Credentials
    from google_auth_oauthlib.flow import InstalledAppFlow
    from googleapiclient.discovery import build

    token = CONFIG / "youtube-token.json"
    creds = Credentials.from_authorized_user_file(str(token), SCOPES) if token.exists() else None
    if creds and creds.expired and creds.refresh_token:
        creds.refresh(Request())
    if not creds or not creds.valid:
        if not secrets.exists():
            sys.exit(f"no OAuth client file at {secrets}: see the setup steps at the top of this script")
        creds = InstalledAppFlow.from_client_secrets_file(str(secrets), SCOPES).run_local_server(port=0)
        CONFIG.mkdir(parents=True, exist_ok=True)
        token.write_text(creds.to_json())
        token.chmod(0o600)
    return build("youtube", "v3", credentials=creds)


class QuotaExceeded(Exception):
    pass


def upload(yt, mp4: Path, title: str, description: str, privacy: str, tags: list[str]) -> str:
    from googleapiclient.errors import HttpError
    from googleapiclient.http import MediaFileUpload

    body = {
        "snippet": {"title": title, "description": description, "categoryId": MUSIC, "tags": tags, "defaultLanguage": "en"},
        "status": {"privacyStatus": privacy, "selfDeclaredMadeForKids": False},
    }
    media = MediaFileUpload(str(mp4), mimetype="video/mp4", chunksize=16 * 1024 * 1024, resumable=True)
    request = yt.videos().insert(part="snippet,status", body=body, media_body=media)
    response, tries = None, 0
    while response is None:
        try:
            status, response = request.next_chunk()
            if status:
                print(f"\r  {status.progress() * 100:5.1f}%", end="", flush=True)
            tries = 0
        except HttpError as e:
            reason = e.error_details[0].get("reason", "") if getattr(e, "error_details", None) else ""
            if e.resp.status == 403 and "quota" in (reason + str(e)).lower():
                raise QuotaExceeded() from e
            if e.resp.status not in (500, 502, 503, 504) or tries >= 6:
                raise
            tries += 1
            wait = 2**tries
            print(f"\n  server error {e.resp.status}, retrying in {wait} s")
            time.sleep(wait)
        except (ConnectionError, TimeoutError, OSError) as e:
            if tries >= 6:
                raise
            tries += 1
            wait = 2**tries
            print(f"\n  {e}, retrying in {wait} s")
            time.sleep(wait)
    print("\r  100.0%")
    return response["id"]


def add_to_playlist(yt, playlist: str, video: str) -> None:
    yt.playlistItems().insert(
        part="snippet", body={"snippet": {"playlistId": playlist, "resourceId": {"kind": "youtube#video", "videoId": video}}}
    ).execute()


def main() -> None:
    ap = argparse.ArgumentParser(description="Upload the Synthmorph showcase videos to YouTube.")
    ap.add_argument("folder", nargs="?", type=Path, default=Path.home() / "Movies" / "Synthmorph Showcase")
    ap.add_argument("--only", nargs="+", metavar="ID", help="upload just these (file names without .mp4)")
    ap.add_argument("--skip", nargs="+", metavar="ID", default=["songs"], help="never upload these (default: songs)")
    ap.add_argument("--privacy", choices=["private", "unlisted", "public"], default="private")
    ap.add_argument("--playlist", metavar="ID", help="also add each video to this playlist")
    ap.add_argument("--secrets", type=Path, default=CONFIG / "youtube-client.json", help="OAuth client JSON")
    ap.add_argument("--dry-run", action="store_true", help="check the files and show what would go up")
    args = ap.parse_args()

    folder = args.folder.expanduser()
    log_path = folder / "uploaded.json"
    done: dict[str, str] = json.loads(log_path.read_text()) if log_path.exists() else {}
    todo = [i for i in order(folder) if i not in args.skip and (not args.only or i in args.only)]

    plan = []
    for vid in todo:
        txt = folder / f"{vid}.txt"
        if not txt.exists():
            sys.exit(f"{vid}.mp4 has no {vid}.txt beside it")
        title, description = read_text(txt)  # check every file before uploading any
        if vid in done:
            print(f"skip {vid}: already up (https://youtu.be/{done[vid]})")
            continue
        plan.append((vid, title, description))
    if not plan:
        print("nothing to upload")
        return
    print(f"{len(plan)} to upload ({args.privacy}); about 6 fit in one day's default quota")
    if args.dry_run:
        for vid, title, description in plan:
            chapters = sum(1 for line in description.splitlines() if line[:1].isdigit() and ":" in line.split(" ")[0])
            print(f"  {vid}.mp4  {title!r}  {len(description)} chars, {chapters} chapters")
        return

    yt = youtube(args.secrets.expanduser())
    for n, (vid, title, description) in enumerate(plan, 1):
        engine = title.split(":", 1)[-1].split("(")[0].strip()
        tags = ["Synthmorph", "synthesizer", "synth presets", "sound design", engine]
        print(f"[{n}/{len(plan)}] {vid}: {title}")
        try:
            video = upload(yt, folder / f"{vid}.mp4", title, description, args.privacy, tags)
        except QuotaExceeded:
            print(f"\nDaily quota used up after {n - 1} uploads. Run the same command again tomorrow: it resumes.")
            sys.exit(2)
        done[vid] = video
        log_path.write_text(json.dumps(done, indent=2) + "\n")
        print(f"  https://youtu.be/{video}")
        if args.playlist:
            try:
                add_to_playlist(yt, args.playlist, video)
            except Exception as e:  # the upload counts; the playlist can be fixed by hand
                print(f"  could not add to the playlist: {e}")
    print("all uploaded")


if __name__ == "__main__":
    main()
