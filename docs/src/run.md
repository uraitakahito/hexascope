# 動かす

Apple Container（`container` CLI）で、release の image を動かす。host（usagescope を動かす機械）の `127.0.0.1` だけに出し、LAN にもインターネットにも開かない。

> [!WARNING]
> usagescope の container を起こす・止める・消す・版を上げるのは、roster では **DevOps Engineer 担当だけ**がする（repo の `.claude/roles/config.jsonc` の `infra.usagescope` は `tpm`で、`--name usagescope`・`container start usagescope`・`container stop usagescope` などに当たる命令は、ほかの担当には断られる）。ほかの担当は `roster ask devops` で頼む。

| 物 | 値 |
|---|---|
| image | `ghcr.io/uraitakahito/usagescope:v<version>`（release に digest がある。arm64） |
| container | `usagescope`（`127.0.0.1:8804` → 中の 8080。メモリは Apple Container の下限の 200 MiB、CPU は 1） |
| URL | host のブラウザから `http://127.0.0.1:8804/`（画面） |
| data | 無い（DB も volume も持たない） |
| 記録 | `container logs usagescope`（stdout だけ。起きた時の行・止める合図・castlist に聞けなかった時の行・守りが断った要求の行。問い合わせごとの行は出さない） |

## 設定

環境変数で渡す。起きる時に 1 度読み、形が違えば、訳を出して起きない。

| 名 | 中身 | 既定 |
|---|---|---|
| `USAGESCOPE_LISTEN` | 待ち受ける所 | `0.0.0.0:8080`（image の既定のままでよい） |
| `USAGESCOPE_CASTLIST_URL` | castlist に聞く先 | 無い（必ず書く） |

- 聞く先は `http://<host>:<port>` の形だけを受ける（path・`https://` は受けない）。
- usagescope は container の中から聞くので、聞く先は同じ network の container の名で書く（container の中の `127.0.0.1` は container 自身で、host の port には届かない）。
- castlist へは、つなぐ先に関わらず `Host: 127.0.0.1` で送る（castlist は、`Host` が `127.0.0.1`・`localhost` でない要求を断る）。castlist には `GET` しか送らない。

## 起こす

```sh
container image pull ghcr.io/uraitakahito/usagescope:v<version>
container run -d --name usagescope -p 127.0.0.1:8804:8080 -m 200M -c 1 -e USAGESCOPE_CASTLIST_URL=http://castlist.box:8080 ghcr.io/uraitakahito/usagescope:v<version>
```

- castlist は container の名 `castlist.box` で届く（既定の network では、Apple Container の DNS が domain `box` の名を答える。domain の付かない名では届かない）。
- **castlist は 2.1.0 から**（2.1.0 で足した `ListUsage` を使う）。それより古い castlist に向けると、usagescope は起きるが、`/api/rows` が 502 になり、画面は「castlist に届きません」と出す。

> [!WARNING]
> `-p` には必ず `127.0.0.1:` を書く。`-p 8804:8080` と書くと LAN に開く。

## 止める・起こし直す・版を上げる

```sh
container stop usagescope
container start usagescope
```

版を上げる時は、止めて消し、新しい版で「起こす」の `container run` を打つ。data を持たないので、写しも移行も無い。戻す時は、前の版で同じことをする。

```sh
container stop usagescope
container delete usagescope
```

- host の機械を起こし直すと止まったままになる。`container system start` の後に `container start usagescope` を打ち、「確かめる」をする。castlist より先に起こしてもよい（castlist が答えなくても起き、画面は「castlist に届きません」と出す。castlist が起きた後に「読み直す」（初めて開いた画面なら「もう 1 度」）を押すか、10 分おきの読み直しを待てば、行が出る）。
- 開いたままのブラウザの画面は、版を上げた後に読み込み直す（画面の file は `ETag` で確かめるので、読み込み直せば新しい版になる）。

## 確かめる

1. `container list` で `usagescope` が `running`。
2. `curl -s http://127.0.0.1:8804/healthz` が `{"status":"ok","version":"<version>","now":"…","web":"built"}` の中身を返す（`version` が起こした版。**`web` が `built`**: 埋め込んだ画面が build した物。`placeholder` なら、画面の入っていない image）。これは usagescope 自身が生きているかで、castlist には聞かない。
3. `lsof -nP -iTCP:8804 -sTCP:LISTEN` が `127.0.0.1:8804` だけを出す（`*:` で始まる行があれば LAN に開いている）。
4. ブラウザで `http://127.0.0.1:8804/` を開き、散布図の画面が出る（[画面](ui.md)）。「castlist に届きません」と出た時は、 `container logs usagescope` の `呼ぶ先に聞けない` の行（`upstream=` 呼ぶ先・`api=` 聞く先・`error=` 詳しい訳。名が引けないのか、port が違うのか、castlist が古い（404）のかは、ここで分かる）を読む。
5. 画面が 403 になる時は、`container logs usagescope` の `refused` の行（`reason="host"` は `Host` が `127.0.0.1`・`localhost` でない、`reason="origin"` は `Origin` の付いた書く要求、`reason="method"` は `GET`・`HEAD` のほかの method）を読む。
6. `container logs usagescope` の頭の行が `usagescope <version> listen=0.0.0.0:8080 castlist=<聞く先>` で終わる。
