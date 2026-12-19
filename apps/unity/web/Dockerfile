# Static image for the Unity WebGPU build, served at /live2/ (k8s/07..09).
# Build context: apps/unity (the build must exist in apps/unity/Builds/web, which git ignores).
# .github/workflows/unity-web-image.yml builds, tests and pushes it.
FROM nginxinc/nginx-unprivileged:1.30.6-alpine
LABEL org.opencontainers.image.source="https://github.com/bkrajendra/Srishti" \
      org.opencontainers.image.description="Srishti Unity client (WebGPU) served at /live2"
COPY web/nginx.conf /etc/nginx/conf.d/default.conf
COPY --chown=101:101 Builds/web /usr/share/nginx/html/live2
EXPOSE 8080
