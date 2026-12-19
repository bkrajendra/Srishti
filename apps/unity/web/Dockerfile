# Static image for the Unity WebGPU build, served at /live2/ (k8s/07..09).
# Build context: apps/unity/web. The build lives in apps/unity/web/dist (Git LFS), put there by
# apps/unity/web/stage.ps1 on the Windows PC; .github/workflows/unity-web-image.yml builds this.
FROM nginxinc/nginx-unprivileged:1.30.6-alpine
LABEL org.opencontainers.image.source="https://github.com/bkrajendra/Srishti" \
      org.opencontainers.image.description="Srishti Unity client (WebGPU) served at /live2"
COPY nginx.conf /etc/nginx/conf.d/default.conf
COPY --chown=101:101 dist /usr/share/nginx/html/live2
EXPOSE 8080
