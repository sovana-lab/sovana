FROM node:22-alpine AS builder

WORKDIR /app
RUN corepack enable && corepack prepare pnpm@10.33.0 --activate

COPY package.json pnpm-lock.yaml pnpm-workspace.yaml tsconfig.base.json ./
COPY packages ./packages
COPY examples/xray-inspector/package.json ./examples/xray-inspector/
COPY specs ./specs

RUN pnpm install --frozen-lockfile --ignore-scripts && pnpm -r --filter "./packages/*" build

FROM node:22-alpine AS runner

WORKDIR /app
RUN corepack enable && corepack prepare pnpm@10.33.0 --activate

COPY --from=builder /app/package.json /app/pnpm-lock.yaml /app/pnpm-workspace.yaml ./
COPY --from=builder /app/examples/xray-inspector/package.json ./examples/xray-inspector/
COPY --from=builder /app/packages/geo-time/package.json /app/packages/geo-time/README.md ./packages/geo-time/
COPY --from=builder /app/packages/geo-time/dist ./packages/geo-time/dist
COPY --from=builder /app/packages/geo-time/data ./packages/geo-time/data
COPY --from=builder /app/packages/kernel/package.json /app/packages/kernel/README.md ./packages/kernel/
COPY --from=builder /app/packages/kernel/dist ./packages/kernel/dist
COPY --from=builder /app/packages/kernel/data ./packages/kernel/data
COPY --from=builder /app/packages/solver/package.json /app/packages/solver/README.md ./packages/solver/
COPY --from=builder /app/packages/solver/dist ./packages/solver/dist
COPY --from=builder /app/packages/solver/data ./packages/solver/data
COPY --from=builder /app/packages/mcp/package.json /app/packages/mcp/README.md ./packages/mcp/
COPY --from=builder /app/packages/mcp/dist ./packages/mcp/dist

RUN pnpm install --offline --frozen-lockfile --prod --ignore-scripts \
  || pnpm install --frozen-lockfile --prod --ignore-scripts

ENTRYPOINT ["node", "/app/packages/mcp/dist/cli.js"]
