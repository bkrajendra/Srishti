# Srishti on Kubernetes

Serves `https://srishti.rajendrakhope.com/` (landing page, `site/`) and
`https://srishti.rajendrakhope.com/live/` (browser observer, API and WebSocket stream) from one
pod. The host runs one world in SQLite on a hostPath volume (`/apps/srishti` on the node).

| File | What |
|---|---|
| `01-namespace.yaml` | Namespace `srishti` |
| `02-persistent-volume.yaml` | hostPath PV `/apps/srishti` (Retain) and its PVC |
| `03-configmap.yaml` | `srishti.toml`: tick rate, checkpoints, cognition and the ₹ spend cap |
| `04-deployment.yaml` | One replica, `Recreate`; init steps fix volume ownership and create the world on first start |
| `05-service.yaml` | ClusterIP on 8080 |
| `06-ingress.yaml` | ingress-nginx + cert-manager `letsencrypt-prod`, TLS secret `tls-2048-srishti`, 1 h WebSocket timeouts |
| `07-unity-web-deployment.yaml` | Unity client (WebGPU build) as static files, nginx-unprivileged, read-only root |
| `08-unity-web-service.yaml` | ClusterIP on 8080 for it |
| `09-unity-web-ingress.yaml` | `/live2` to the Unity web build (same host and certificate as 06) |
| `srishti-secret.example.yaml` | Template for `srishti-secrets` (admin token, optional model keys) |

## Prerequisites

- ingress-nginx and the `letsencrypt-prod` ClusterIssuer already in the cluster (same as the other sites).
- DNS: `srishti.rajendrakhope.com` A/CNAME to the ingress.
- The image `ghcr.io/bkrajendra/srishti:<version>`, built by `.github/workflows/image.yml` on every push to `main` that touches the app. Run it once by hand (Actions > image > Run workflow) for the first image.

## First deploy

```sh
kubectl apply -f k8s/01-namespace.yaml

# ghcr packages start private; pull secrets are per namespace (PAT with read:packages)
kubectl -n srishti create secret docker-registry ghcr-pull-secret \
  --docker-server=ghcr.io --docker-username=bkrajendra --docker-password=<PAT>

# admin token (required) and OpenRouter key for the or-haiku model (optional)
kubectl -n srishti create secret generic srishti-secrets \
  --from-literal=SRISHTI_ADMIN_TOKEN="$(openssl rand -hex 32)" \
  --from-literal=OPENROUTER_API_KEY="sk-or-v1-..."

kubectl apply -k k8s/
kubectl -n srishti rollout status deployment/srishti
kubectl -n srishti logs deploy/srishti -c init-world     # world id on first start
```

Keep the admin token: the observer asks for it (top bar) before pause, speed, model or
intervention controls work. Visitors only watch.

## Update

```sh
# after the image workflow has pushed the new image
kubectl -n srishti rollout restart deployment/srishti
```

The old pod gets SIGTERM, saves a checkpoint and releases the world lease before the new pod
starts (`Recreate`, 60 s grace). Simulated time does not pass while the pod is down.

To pin a build instead of the moving version tag, set the image to `:sha-<commit>` in
`04-deployment.yaml` (both the `init-world` and `host` containers). Bumping `version` in the root
`Cargo.toml` changes the tag; update the two image lines to match.

## Models and keys

The ConfigMap enables `or-haiku` (Claude Haiku 4.5 through OpenRouter) as the default mind,
with the offline `scripted` mind as fallback. The Deployment reads `OPENROUTER_API_KEY` from
`srishti-secrets`; it is optional, and without it the model shows as unavailable and people
use `scripted`.

Add or change the key on a running cluster (keys go in a Secret, never in the ConfigMap):

```sh
# secret already exists: add or replace just this key
kubectl -n srishti patch secret srishti-secrets --type merge \
  -p '{"stringData":{"OPENROUTER_API_KEY":"sk-or-v1-..."}}'

# or recreate it with both keys
kubectl -n srishti create secret generic srishti-secrets \
  --from-literal=SRISHTI_ADMIN_TOKEN="<your admin token>" \
  --from-literal=OPENROUTER_API_KEY="sk-or-v1-..." \
  --dry-run=client -o yaml | kubectl apply -f -

kubectl apply -f k8s/03-configmap.yaml -f k8s/04-deployment.yaml
kubectl -n srishti rollout restart deployment/srishti
kubectl -n srishti logs deploy/srishti -c host | grep -i "model available"   # expect or-haiku
```

Env vars and ConfigMaps are read at start, so restart after any key or config change.
`monthly_cap_inr` in the ConfigMap caps spend on priced models (₹500 here); `or-haiku` is
priced at ₹88 / ₹440 per million input / output tokens. The observer's **Minds and spend**
panel shows spend and can change the cap with the admin token. More OpenRouter models: add
`SRISHTI_OPENROUTER_MODELS` to the Secret or more `[[cognition.models]]` blocks.

## Operations

- Health: `/live/health` (liveness), `/live/ready` (readiness), metrics at `/live/metrics`.
- Data: `/apps/srishti/srishti.db` (+ `-wal`, `-shm`) on the node. Back up with the pod scaled to
  0, or with `sqlite3 srishti.db ".backup /backup/srishti.db"` while it runs.
- New world: scale to 0, move `srishti.db*` aside on the node, scale to 1; `init-world` creates a
  fresh one.
- Resources: requests 250m / 256 Mi, limits 2 CPU / 1 Gi. Raise the memory limit before raising
  population limits into the hundreds.
- Local check of the same image: `docker run --rm -p 8080:8080 -e SRISHTI_ADMIN_TOKEN=dev
  -e SRISHTI_BASE_PATH=/live ghcr.io/bkrajendra/srishti:0.1.0 run` needs a world first; run the
  same image with `init --if-empty` against a mounted `/var/lib/srishti/data`.

## Unity client at /live2

`https://srishti.rajendrakhope.com/live2/` serves the Unity client's WebGPU build. It is static
(no secrets) and talks to the world at `/live/` on the same site. Visitors need a browser with
WebGPU (recent Chrome, Edge or Safari); others can use the observer at `/live/`. If the view stays
blank on some device, or something is missing from it, `/live2/?gpu` shows the graphics chip,
the shaders its driver refused and the browser's other GPU errors.

Unity needs a licence, so the build is made on the Windows PC. GitHub Actions
(`.github/workflows/unity-web-image.yml`) puts it into the image, tests that and pushes
`ghcr.io/bkrajendra/srishti-unity-web:<Cargo version>`, `sha-<commit>` and `latest`:

```powershell
# 1. In Unity, choose Srishti > Build for the web (to apps/unity/Builds/web)
# 2. Upload it to the draft release "unity-web-builds" (keep it a draft) and note its checksum
powershell -File apps/unity/web/send-build.ps1
# 3. Commit and push apps/unity/web/build.txt: the workflow runs
```

First time: `kubectl apply -f k8s/07-unity-web-deployment.yaml -f k8s/08-unity-web-service.yaml -f k8s/09-unity-web-ingress.yaml`. After each new push:

```sh
kubectl -n srishti rollout restart deployment/srishti-unity-web
```

The script and the workflow refuse a build folder that contains `.pem`, `.key`, `.pfx`, `.p12` or
`.env` files. The ghcr package starts private; the existing `ghcr-pull-secret` covers it.
