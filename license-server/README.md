# RAINYDIVE Онлайн Лиценз Сервер (Cloudflare Worker + D1)

Энэхүү хавтас нь **RAINYDIVE v2.4.0**-ийн 3 хоногийн үнэгүй туршилт болон `RAINY-XXXX-XXXX-XXXX` лицензийн түлхүүрийн удирдлагын Cloudflare Worker серверийг агуулна.

## Бүрэлдэхүүн
- **Worker:** `rainydive-license-api` (`https://rainydive-license-api.ssboroostore.workers.dev`)
- **D1 өгөгдлийн сан:** `rainydive-licenses`
- **Криптограф гарын үсэг:** Ed25519 (сервер гарын үсэг зурна, десктоп апп зөвхөн нийтийн түлхүүрээр офлайн баталгаажуулна)

## Админ CLI ашиглах
```bash
export RAINYDIVE_LICENSE_URL="https://rainydive-license-api.ssboroostore.workers.dev"
export RAINYDIVE_ADMIN_KEY="<таны-админ-түлхүүр>"

# Сервер шалгах
node license-server/admin-cli.mjs health

# Шинэ лиценз үүсгэх (жишээ нь 365 хоног, 2 төхөөрөмж)
node license-server/admin-cli.mjs create --name "Бат" --email "bat@example.com" --plan pro --devices 2 --days 365

# Хугацаагүй (lifetime) лиценз үүсгэх
node license-server/admin-cli.mjs create --name "VIP Хэрэглэгч" --lifetime

# Бүх лицензүүдийг харах
node license-server/admin-cli.mjs list

# Лиценз цуцлах / сэргээх
node license-server/admin-cli.mjs revoke RAINY-XXXX-XXXX-XXXX
node license-server/admin-cli.mjs unrevoke RAINY-XXXX-XXXX-XXXX
```
