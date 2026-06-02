# 06 — token 分類

分割の後、すべての単語 token は4分類のいずれかに入ります。v0 は A・B・D を完全に
実装し、C(Ambiguous)は今は単純な既定で扱い、本来の仕組み(scorer)は後に回します。

## A. Protected(保護)

変換せずそのまま残す。`protector.rs` がルール**または**保護辞書で検出します:

```text
getUserData   src/main.rs   package.json   README   UPPER_CASE   sha1
cache   error   commit   branch   payload   transition   arctx   null   true
```

ルール: 大文字 / `_` / `/` / 数字 / `.拡張子` を含む、または `protect.tsv` にある。

## B. Romaji Japanese(ローマ字日本語)

変換対象。日本語に写像される小文字ローマ字:

```text
kono   kansuu   namae   modoriti   suru   site   naosite   tuika   sakujo
```

加えて、`typo.tsv` が先に直す typo 形(`nmae → namae`)。

## C. Ambiguous(曖昧)

文脈次第 —— 日本語にも英単語にもなり得る:

```text
site   model   agent   file   error   test   cache   line   commit
```

`site` が典型例:

```text
kono kansuu wo naosite   →   site = して
web site wo mite         →   site はそのまま "site"
```

**v0 の方針:** 曖昧性解決は辞書駆動で、文脈は見ません。英語として残したい token
(`cache`・`error`・`file`・`test` …)は `protect.tsv` に入れて A 分類にします。
変換したい token(`site → して`)は変換辞書に入れます。これで spec の全ケースが文脈
解析なしに正しく解けます。

**将来(v3+):** 真の文脈曖昧性解決は `scorer.rs` に置きます —— 例: 周辺がローマ字
日本語なら `して` を優先し、周辺が英語なら `site` を残す。判定はすでに scorer を通る
設計なので、追加しても分割や backend を乱しません。

## D. Symbol / whitespace(記号・空白)

空白の連続は tokenizer が保持し、join のルールで扱います(変換済み Piece どうしの
間だけ落とす —— [03-パイプライン](03-パイプライン.md) 参照)。それ以外の記号は v0
では単語 token に同居します。記号専用の処理は後の改良です。
