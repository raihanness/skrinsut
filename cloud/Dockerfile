FROM node:24-bookworm-slim
WORKDIR /app
COPY package*.json ./
RUN npm ci --omit=dev --no-fund --no-audit && mkdir /data && chown node:node /data
COPY server.mjs keys.mjs gallery.mjs ./
COPY web/ web/
USER node
ENV HOST=0.0.0.0 PORT=47831 DATA_DIR=/data
EXPOSE 47831
CMD ["node","server.mjs"]
