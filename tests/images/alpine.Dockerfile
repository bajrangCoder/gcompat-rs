# Alpine with what the tested programs need. EXTRA adds Alpine's gcompat for the
# baseline; gcompat-rs is copied in when the container starts.
FROM alpine:3.21
ARG EXTRA=
RUN apk add --no-cache libstdc++ libgcc libatomic icu-libs icu-data-full tzdata ca-certificates python3 nodejs $EXTRA
