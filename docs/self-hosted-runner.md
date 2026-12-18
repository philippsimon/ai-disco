# Self-hosted Mac runner (optional)

CI can run the macOS build on the owner's Mac instead of GitHub's
`macos-latest` runner. That is faster because the Mac keeps its Rust build
cache between runs and there is no queue for hosted macOS machines.

## How CI picks the runner

The `runner` job in `.github/workflows/ci.yml` runs first on `ubuntu-latest`
and decides where `build (macos-latest)` runs:

| Situation | macOS build runs on |
| --- | --- |
| Mac runner online and idle | the Mac (`self-hosted`, `ai-disco-mac`) |
| Mac offline, busy, or secret `RUNNER_STATUS_TOKEN` missing | GitHub `macos-latest` |
| Pull request from a fork | GitHub `macos-latest`, always |

The `check` job (Linux) and the Windows build always stay on GitHub's runners.

## Security

The repository is public, and GitHub warns that a self-hosted runner in a
public repository can run code from anyone's pull request. Three layers keep
that off the Mac:

1. **CI never sends fork PRs to the Mac** (the `runner` job above).
2. **Job guard on the Mac.** `scripts/runner/job-guard.sh` is installed as the
   runner's job-started hook, outside the repository checkout. It fails every
   job that is not a push, a manual run, or a pull request from a branch of
   this repository. A fork PR that edits the workflow to target the Mac is
   still refused, because the hook lives on the Mac and the PR cannot change it.
3. **Approval for outside contributors.** In *Settings → Actions → General →
   Approval for running fork pull request workflows from contributors*,
   choose *Require approval for all external contributors*. Workflows from
   forks then only run after the owner approves them.

Only people with write access can push branches to this repository, so
everything that reaches the Mac is code they could already merge.

## Setup (once)

### 1. Token for the runner check

The `runner` job needs to see whether the Mac is online. `GITHUB_TOKEN` cannot
list runners, so create a fine-grained token:

1. <https://github.com/settings/personal-access-tokens/new>
2. Repository access: *Only select repositories* → `ai-disco`.
3. Permissions → Repository → *Administration*: **Read-only**. Nothing else.
4. Save it as repository secret `RUNNER_STATUS_TOKEN`
   (*Settings → Secrets and variables → Actions*, or
   `gh secret set RUNNER_STATUS_TOKEN -R philippsimon/ai-disco`).

Without the secret, CI simply uses GitHub's runners.

### 2. Install the runner on the Mac

Prerequisites: Xcode Command Line Tools (`xcode-select --install`) and `jq`
(built into macOS 15 and later, otherwise `brew install jq`). Node and Rust are
installed by the workflow itself.

Open *Settings → Actions → Runners → New self-hosted runner*, choose macOS and
your architecture, and run the *Download* commands shown there in
`~/actions-runner`. On Apple Silicon pick **ARM64** even if your terminal runs
under Rosetta (`sysctl -n hw.optional.arm64` prints `1`): an x64 runner runs
under Rosetta and every link step fails with
`xcrun: unable to load libxcrun ... need 'x86_64'`. Then, in the same folder:

```sh
cd ~/actions-runner

# Job guard (read it first: it is short)
curl -fsSL https://raw.githubusercontent.com/philippsimon/ai-disco/main/scripts/runner/job-guard.sh -o job-guard.sh
chmod +x job-guard.sh

# Register; TOKEN is the one shown on the "New self-hosted runner" page
./config.sh --url https://github.com/philippsimon/ai-disco --token TOKEN \
  --name "$(scutil --get LocalHostName)" --labels ai-disco-mac --unattended

# Guard hook and a Rust build cache that survives workspace cleanup
echo "ACTIONS_RUNNER_HOOK_JOB_STARTED=$HOME/actions-runner/job-guard.sh" >> .env
echo "CARGO_TARGET_DIR=$HOME/actions-runner/_cargo-target" >> .env

# Start automatically whenever you are logged in
./svc.sh install
./svc.sh start
```

To pause it: `./svc.sh stop` (CI falls back to GitHub). To run it only by hand
instead of as a service, skip `svc.sh` and start `./run.sh` when you want it.

### Remove it

```sh
cd ~/actions-runner
./svc.sh stop && ./svc.sh uninstall
./config.sh remove --token TOKEN   # token from Settings → Actions → Runners → the runner → Remove
```

## Notes

- The `runner` job logs every registered runner with status and labels. If
  the Mac is online but not used, check that it has the label `ai-disco-mac`
  (*Settings → Actions → Runners → the runner → Labels*).

- The runner uses your macOS account. For extra isolation, create a separate
  standard macOS user and install the runner there.
- When the Mac goes offline after the `runner` job picked it, the macOS build
  waits until the Mac is back or the run is cancelled. Re-run the workflow to
  fall back to GitHub.
