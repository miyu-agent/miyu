
# 标准输入是订阅，印出每个 entry 的标签，照订阅的先后，一行一个（同 crates/miyu-cli/src/upgrade/feed.rs）：只认每个 <entry>
# 里第一个 href 带 /releases/tag/ 的 <link>。正文 <content> 是转义过的网页，里面的 <、" 写成了 &lt;、&quot;，不会被认成链接。
# 没有 <feed、没有 </feed> 的（网页、空的、读到一半的）不是订阅，退出码 3。不用 jq、不用 XML 的工具：mawk、macOS 的 awk 都认。
feed_tags() {
  awk '
    { text = text $0 "\n" }
    END {
      if (index(text, "<feed") == 0 || index(text, "</feed>") == 0) exit 3
      rest = text
      while ((at = index(rest, "<entry")) > 0) {
        after = substr(rest, at + 6, 1)
        rest = substr(rest, at + 6)
        # <entries 这样的别的元素不算。
        if (after != ">" && after != " " && after != "\t" && after != "\r" && after != "\n") continue
        stop = index(rest, "</entry>")
        if (stop == 0) stop = length(rest) + 1
        entry = substr(rest, 1, stop - 1)
        rest = substr(rest, stop)
        while ((at = index(entry, "<link")) > 0) {
          entry = substr(entry, at)
          gt = index(entry, ">")
          if (gt == 0) gt = length(entry) + 1
          link = substr(entry, 1, gt - 1)
          entry = substr(entry, gt)
          start = index(link, "href=\"")
          if (start == 0) continue
          href = substr(link, start + 6)
          quote = index(href, "\"")
          if (quote == 0) continue
          href = substr(href, 1, quote - 1)
          start = index(href, "/releases/tag/")
          if (start == 0) continue
          tag = substr(href, start + 14)
          if (tag != "" && index(tag, "/") == 0) { print tag; break }
        }
      }
    }
  '
}

# 标准输入是标签，印出能算的，新的在前，一行一个（同 crates/miyu-cli/src/upgrade/plan.rs 的 candidates）。$1 是 stable（只要
# 正式版）或 any（预发布也算）。
#   - 只认现在的版本号 v<年>.<月>.<第几版>，可以接 -<预发布>（设计 59）：仓库里还留着旧版 Miyu 的发行版（v0.7.x）和早先演练的
#     v0.0.0，它们的包不是这个脚本装得了的，一律跳过（施工 WD-8）。
#   - 订阅里没有「预发布」的标记，照标签认：带 - 的（v2026.11.0-rc.1）是预发布。
#   - 照版本号排（semver）：数字逐段比；带预发布的排在同号正式版前面；预发布逐段比，都是数字的照数字（rc.10 在 rc.9 后面），
#     数字排在字前面，前面都一样的段少的在前。办法是给每个标签拼一个按字节排就对的键，再 sort。同一个版本只算一次。
candidates() {
  awk -v want="$1" '
    function pad(digits) {
      while (length(digits) < 20) digits = "0" digits
      return digits
    }
    /^v[0-9][0-9][0-9][0-9]\.[0-9]+\.[0-9]+(-[0-9A-Za-z]+(\.[0-9A-Za-z]+)*)?$/ {
      version = substr($0, 2)
      dash = index(version, "-")
      if (dash > 0) {
        core = substr(version, 1, dash - 1)
        pre = substr(version, dash + 1)
      } else {
        core = version
        pre = ""
      }
      if (pre != "" && want != "any") next
      split(core, number, ".")
      key = pad(number[1]) "." pad(number[2]) "." pad(number[3])
      if (pre == "") {
        # 正式版的 ~ 排在预发布的 - 后面。
        key = key "~"
      } else {
        key = key "-"
        count = split(pre, field, ".")
        # 每段后面跟一个 !（比数字、字母都小），段少的就排在前面。
        for (i = 1; i <= count; i++) {
          if (field[i] ~ /^[0-9]+$/) key = key "0" pad(field[i]) "!"
          else key = key "1" field[i] "!"
        }
      }
      print key " " $0
    }
  ' | LC_ALL=C sort -r | awk '$1 != last { print $2 } { last = $1 }'
}

# 挑一个能装的发布，印出它的标签，它的 SHA256SUMS 留在 ${WORK}/SHA256SUMS；都不成的什么都不印。$1 同 candidates。
# 同 miyu upgrade（crates/miyu-cli/src/upgrade/flow.rs 的 usable，施工 UP-4）：读订阅，下载地址照标签拼，从新到旧一个一个试，
# SHA256SUMS 回 404 的（作废的 rc.3 那样：订阅里有、没传包）跳过、接着试更旧的；回别的错的停下。
find_release() {
  code=$(curl -sS -L -o "${WORK}/releases.atom" -w '%{http_code}' "${FEED}" 2>> "${LOG}") \
    || die "无法连接 GitHub（${FEED}）" "can't reach GitHub (${FEED})"
  [ "${code}" = 200 ] || die "GitHub 返回 HTTP ${code}（${FEED}）" "GitHub answered ${code} (${FEED})"
  feed_tags < "${WORK}/releases.atom" > "${WORK}/tags" \
    || die "无法读取发行版列表：${FEED} 返回的不是 Atom 订阅，检查网络或代理后重试" \
           "can't read the release list: ${FEED} isn't an Atom feed; check your network or proxy and try again"
  candidates "$1" < "${WORK}/tags" > "${WORK}/candidates"
  while read -r tag; do
    url="${BASE}/${tag}/SHA256SUMS"
    code=$(curl -sS -L -o "${WORK}/SHA256SUMS" -w '%{http_code}' "${url}" < /dev/null 2>> "${LOG}") \
      || die "无法连接 GitHub（${url}）" "can't reach GitHub (${url})"
    case "${code}" in
      200) printf '%s\n' "${tag}"; return 0 ;;
      404) ;;
      *) die "GitHub 返回 HTTP ${code}（${url}）" "GitHub answered ${code} (${url})" ;;
    esac
  done < "${WORK}/candidates"
  rm -f "${WORK}/SHA256SUMS"
}

# 下载 $1 到 $2；不成的停。curl 的报错进日志（die 印出来）。
fetch() {
  curl -fsSL -o "$2" "$1" 2>> "${LOG}" || die "无法下载 $1" "can't download $1"
}

# 下载大文件（压缩包、系统包）$1 到 $2：标准错误是终端的显示 curl 的进度条，下完擦掉那一行；不是终端的（被管道接走、写进文件）
# 同 fetch。
download() {
  if [ -t 2 ] && [ "${TERM:-dumb}" != dumb ]; then
    curl -fL --progress-bar -o "$2" "$1" || die "无法下载 $1" "can't download $1"
    # 进度条下完换一行：回到它那一行、清掉。
    printf '%s[1A%s[2K' "${ESC}" "${ESC}" >&2
  else
    fetch "$1" "$2"
  fi
}

# 照写在这里的公钥核 SHA256SUMS 的签名。核得了却核不过的停；这台的 openssl 不认 Ed25519 的：$3 是 strict（用 root 装系统包，D-7）
# 的停下、说先装 openssl，别的接着装。核过的 SIGNED=1；没核的 SIGNED=0、UNSIGNED 是为什么，「核对」那一步印出来（checked）。
verify_signature() {
  sums="$1"
  sig="$2"
  strict="${3:-}"
  key_of_sig=$(tr ',' '\n' < "${sig}" | sed -n 's/.*"key"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)
  [ "${key_of_sig}" = "${KEY_ID}" ] \
    || die "SHA256SUMS 的签名来自其他密钥（${key_of_sig}），不安装" "SHA256SUMS is signed by another key (${key_of_sig}); not installing"
  if ! command -v openssl >/dev/null 2>&1; then
    [ "${strict}" != strict ] || unverifiable
    SIGNED=0
    UNSIGNED=$(pick "没有核对签名（这台机器没有 openssl），只核对了 SHA-256" "signature not checked (no openssl here); checked SHA-256 only")
    return 0
  fi
  pem="${WORK}/release.pem"
  {
    echo "-----BEGIN PUBLIC KEY-----"
    # Ed25519 公钥的 DER 前缀（RFC 8410）加上 32 字节的公钥。
    { printf '\060\052\060\005\006\003\053\145\160\003\041\000'; printf '%s' "${KEY}" | openssl base64 -d -A; } | openssl base64 -A
    echo
    echo "-----END PUBLIC KEY-----"
  } > "${pem}"
  tr ',' '\n' < "${sig}" | sed -n 's/.*"signature"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1 \
    | openssl base64 -d -A > "${WORK}/sums.sig"
  # 认不认 Ed25519：读得了这把公钥、pkeyutl 有 -rawin（OpenSSL 3 起）。macOS 自带的 LibreSSL 两样都不行。
  if ! openssl pkey -pubin -in "${pem}" -noout >/dev/null 2>&1 \
    || ! openssl pkeyutl -help 2>&1 | grep -q -- '-rawin'; then
    [ "${strict}" != strict ] || unverifiable
    SIGNED=0
    UNSIGNED=$(pick "没有核对签名（这台机器的 openssl 不支持 Ed25519，不是签名有问题），只核对了 SHA-256" \
                    "signature not checked (this machine's openssl doesn't support Ed25519; the signature isn't broken); checked SHA-256 only")
    return 0
  fi
  openssl pkeyutl -verify -pubin -inkey "${pem}" -rawin -in "${sums}" -sigfile "${WORK}/sums.sig" >/dev/null 2>&1 \
    || die "SHA256SUMS 的签名核对失败，不安装" "the signature on SHA256SUMS doesn't match; not installing"
  SIGNED=1
}

# 「核对」那一步做完：核过签名的打勾；没核的印「!」、为什么和怎么自己核。
checked() {
  if [ "${SIGNED}" = 1 ]; then
    done_step "$(pick 核对签名和哈希 'Check signature and hash')"
  else
    partly "$(pick 核对哈希 'Check hash')" "${UNSIGNED}"
    printf '    %s\n' "$(pick "如果要核对签名，运行：gh attestation verify <文件> -R ${REPO}" "To check the signature: gh attestation verify <file> -R ${REPO}")"
  fi
}

# 「找版本」那一步做完：$1 是挑中的版本。
found() {
  if [ -n "${WANT}" ]; then
    done_step "$(pick 找到指定版本 'Find given version')" "$1"
  else
    done_step "$(pick 找到最新版本 'Find latest version')" "$1"
  fi
}


# 装系统包时核不了签名：停下（D-7，主人 2026-11-30 定）。
unverifiable() {
  advise "先安装 openssl（OpenSSL 3），再重新运行：" "Install openssl (OpenSSL 3), then run again:"
  advise_run "$(again)"
  advise "或者装进家目录（只核对 SHA-256）：" "Or install into your home folder (SHA-256 only):"
  advise_run "$(again --home)"
  die "用 sudo 安装系统包之前必须核对 SHA256SUMS 的签名，这台机器没有支持 Ed25519 的 openssl" \
      "the signature on SHA256SUMS must be checked before installing system packages with sudo, and this machine has no openssl that supports Ed25519"
}

# 照 --version、--prerelease 挑一版，印出标签；它的 SHA256SUMS 留在 ${WORK}/SHA256SUMS。
choose_release() {
  if [ -n "${WANT}" ]; then
    # 指定了版本的不读订阅。
    fetch "${BASE}/v${WANT}/SHA256SUMS" "${WORK}/SHA256SUMS"
    printf 'v%s\n' "${WANT}"
  elif [ "${PRE}" = 1 ]; then
    tag=$(find_release any) || exit 1
    [ -n "${tag}" ] || die "未找到可用的发行版" "no release found"
    printf '%s\n' "${tag}"
  else
    tag=$(find_release stable) || exit 1
    if [ -z "${tag}" ]; then
      # 订阅里有预发布的提示加 --prerelease（同 plan::has_pre）。
      if candidates any < "${WORK}/tags" | grep -q -- '-'; then
        advise "如果要安装预发布版，运行：" "To install a pre-release, run:"
        advise_run "$(again --prerelease)"
        die "还没有正式版" "no stable release yet"
      fi
      die "未找到可用的发行版" "no release found"
    fi
    printf '%s\n' "${tag}"
  fi
}

# 照 ${WORK}/SHA256SUMS 核下载好的 $1（文件名 $2）的 SHA-256；清单里没有、对不上的停。
checksum() {
  want=$(awk -v f="$2" '$2 == f || $2 == "*" f { print $1 }' "${WORK}/SHA256SUMS")
  [ -n "${want}" ] || die "SHA256SUMS 里没有 $2" "$2 isn't listed in SHA256SUMS"
  got=$(sha256 "$1")
  [ "${got}" = "${want}" ] || die "$2 的 SHA-256 和清单不一致，不安装" "the SHA-256 of $2 doesn't match; not installing"
}
