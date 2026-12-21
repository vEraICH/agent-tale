# The container image of Agent-Tale's two programs (rust-08d): the static Linux programs of a
# release and their licence, and nothing else. No shell, no C library, no base image: the build
# pulls nothing from any registry. Built by tools/image/build.sh, from a release's own archive,
# which it checks first; .github/workflows/image.yml runs it.
#
# It decides nothing about the remote door (rust-07): no port, no volume, no door command. With
# no command it prints agent-tale's help and stops. A journal is mounted at /journal.
FROM scratch

ARG VERSION
ARG REVISION

LABEL org.opencontainers.image.title="agent-tale" \
      org.opencontainers.image.description="Agent-Tale's two programs: agent-tale builds a journal into a website; agent-tale-mcp is the door to a journal, for an assistant." \
      org.opencontainers.image.source="https://github.com/vEraICH/agent-tale" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${REVISION}" \
      org.opencontainers.image.licenses="MIT"

# One tree, made by build.sh: /usr/local/bin/agent-tale, /usr/local/bin/agent-tale-mcp, /LICENSE.
# Its folders and files carry the release's time, so the same archive makes the same image.
COPY rootfs/ /

# Both programs are found by name.
ENV PATH=/usr/local/bin
# A user that is not root, by number: the image has no /etc/passwd to name one.
USER 65532:65532
WORKDIR /journal
CMD ["agent-tale", "--help"]
