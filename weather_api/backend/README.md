# Weather API

Uses a 3rd party API to fetch weather data and serves to the user with added caching and rate-limiting

## Features

- **Weather Lookup API**
  - Fetches real-time weather information for a specified location using the Visual Crossing Weather API.

- **Redis Caching**
  - Caches weather responses in Redis for **12 hours** to reduce API calls and improve response times.

- **IP-based Rate Limiting**
  - Limits each client IP to **10 requests per minute** using Redis-backed counters.

- **Automatic Cache Expiration**
  - Cached weather data is automatically removed after its TTL expires.

- **Concurrent Request Handling**
  - Uses Actix Web's asynchronous runtime with multiple worker threads for handling concurrent requests efficiently.

- **Connection Multiplexing**
  - Uses Redis multiplexed asynchronous connections to efficiently serve multiple concurrent operations.

- **Graceful Error Handling**
  - Returns appropriate HTTP status codes and JSON error responses for invalid input, Redis failures, rate limits, and third-party API errors.

- **HTTP Client Integration**
  - Uses `reqwest` for asynchronous communication with the third-party weather service.

- **Lightweight Microservice Architecture**
  - Designed as a stateless backend service with Redis handling caching and rate limiting.
