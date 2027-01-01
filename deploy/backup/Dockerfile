# Backs up the database, encrypted (docs/operators/backups.md). Compose builds it:
#   docker compose -f deploy/compose.yaml --profile backups up --build
# Its tools have to be as new as the database, so it's the same image.
FROM postgres:17-alpine
RUN apk add --no-cache age
COPY hushfire-backup /usr/local/bin/hushfire-backup
VOLUME /backups
ENTRYPOINT ["/usr/local/bin/hushfire-backup"]
CMD ["every-day"]
