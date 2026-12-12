# 写网页包

> <sub>本文档由 Anthropic 的 Claude Opus 5.5 生成。</sub>

网页界面（`webui`）是由一个个“网页包”拼起来的：左栏、输入框、右侧边栏、设置页都是网页包挂上去的。你的软件包在清单里写 `[web] dir` 以后，网页界面会把那个目录当成一个网页包，和出厂的网页包一样加载。这一页讲网页包的目录怎么摆、能挂到哪些位置、能用哪些服务，以及写样式要用的颜色变量，最后给一个往右侧边栏挂一张卡的完整例子。

读这一页需要会一点 JavaScript 和 CSS。清单里 `[web]` 这张表的写法见 [清单](manifest.md#web)；如果你只想显示几行数据、放几个按钮，用 [界面块](ui-surfaces.md#界面块) 更省事，而且终端界面也能显示。

## 目录结构

`[web] dir` 指向的目录就是一个网页包，例如：

```text
worldclock/
├── package.toml
└── web/
    ├── manifest.json   # 网页包的清单
    ├── index.js        # 入口
    └── style.css       # 样式（可选）
```

`manifest.json` 是一个 JSON 对象，常用的几格：

| 格 | 写什么 |
|---|---|
| `name` | 给人看的名字，按语言写，例如 `{"zh": "世界时钟", "en": "World clock"}`。设置页 `软件包` 里会列出这个名字。 |
| `inject` | 要用到的服务，例如 `["slots", "core"]`。名字后面加 `?` 表示有就用、没有也能运行。没写进来的服务，用到时会报错。 |
| `styles` | 样式文件，相对于这个目录，例如 `["style.css"]`。 |
| `text` | 界面上的字，按语言写，例如 `{"zh": {"title": "世界时钟"}, "en": {"title": "World clock"}}`。缺少的语言会退回 `zh`。 |
| `settings` | 设置项（可选），写法和出厂网页包相同。 |

- `id` 不需要写：网页包的编号就是核心里的软件包编号，写了也会被替换。
- 网页包一律算作可选的，人可以在设置页 `软件包` 里单独停用它，停用以后不影响核心那边的软件包。
- 如果核心那边停用或卸载了这个软件包，网页包会当场撤下；装上、启用时当场加载。

`index.js` 导出一个 `apply(ctx)` 函数，网页界面加载这个包时调用它一次：

```js
export function apply(ctx) {
  // 在这里往挂载位里挂东西、听事件、用服务
}
```

不要在模块的最外层保存状态：包被停用再启用时，`apply` 会重新运行一次。包里的文件互相引用时写相对地址，例如 `import { cities } from './cities.js'`。

> 升级软件包以后，浏览器还保留着旧的脚本，网页界面会提示 `「名字」有变化，刷新页面后生效`，刷新页面即可。

## ctx 能做什么

`ctx` 是这个网页包自己的上下文。通过它登记的东西都记在这个包名下，包被停用、卸载时会按相反的顺序全部撤回，所以你不需要自己清理。

| 写法 | 作用 |
|---|---|
| `ctx.id` | 这个包的编号，也就是核心里的软件包编号。 |
| `ctx.<服务>` | 使用 `inject` 里写了的服务，见下面的「服务」。 |
| `ctx.effect(fn)` | 做一件事，`fn` 交回撤回的函数；包撤下时调用它。 |
| `ctx.on(事件, fn)` | 听一个事件，例如 `session.opened`（换了正在看的会话）、`status.changed`（AI 回答时的状态，见下面的「运行状态」）。 |
| `ctx.text(路径, 字段)` | 取清单 `text` 里的字，按界面语言挑选，例如 `ctx.text('title')`。 |
| `ctx.config`、`ctx.watchConfig(fn)` | 设置项现在的值；设置项改了以后通知你。 |

### 服务

服务要先写进 `manifest.json` 的 `inject` 才能用。扩展最常用的几个：

| 服务 | 用法 |
|---|---|
| `slots` | 往挂载位里挂东西：`ctx.slots.mount(位置, 一项)`，交回撤下这一项的函数。 |
| `core` | 和核心通信：`ctx.core.request(方法, 参数)` 发一个请求，交回 `Promise`；例如 `ctx.core.request('package.call', {package: ctx.id, method: 'refresh'})` 调用你自己程序登记的方法。`ctx.core.onPush(fn)` 收核心推来的消息。 |
| `composer` | 输入框：`ctx.composer.say(字)` 在输入框上方弹一句提示。 |
| `storage` | 记在这个浏览器里的小数据：`ctx.storage.get(键, 默认值)`、`ctx.storage.set(键, 值)`。 |
| `chat` | 正在看的会话：`ctx.chat.current()` 交回会话编号，新会话的首页交回 `null`。 |
| `host` | 宿主的能力：`ctx.host.clipboard.write(字)` 写进剪贴板，`ctx.host.open(地址)` 用浏览器打开一个地址。 |

### 运行状态

AI 回答时的状态通过事件 `status.changed` 交给网页包，出厂的运行状态行（输入框上面那一行，网页包 `pulse`）也只用它。你可以在设置页 `软件包` 里停用 `运行状态行`，再挂一个自己的，用自己的样子画整行。

`ctx.on('status.changed', fn)` 登记时马上收到一次现在的状态，以后每次有变化再收到一次。没在回答时 `fn` 收到 `null`，在回答时收到这样一个对象：

| 名字 | 说明 |
|---|---|
| `session` | 正在看的会话的编号 |
| `turn` | 这是第几轮 |
| `start` | 这一轮开始的时刻（毫秒） |
| `waited_ms` | 等人批准、回答一共花了多少毫秒，不算进用时 |
| `waiting_since` | 正在等人时，从哪一刻（毫秒）开始等的；没在等是 `null` |
| `waiting` | 在等什么：`'approve'` 是等人批准，`'ask'` 是等人回答 AI 的提问，没在等是 `null` |
| `retry` | 在等重试时是 `{attempt, limit, message, failover, due, stalled}`：第几次、最多几次、出错的原话、是不是换了端点马上再试、什么时候再试（毫秒，可能没有）、是不是模型连上了却一直不出字；没在重试是 `null` |
| `compacting` | 正在压缩上下文（出厂的运行状态行这时不显示） |
| `beat` | 一个字符串，这一轮多了一步、一步做完时就会变，可以用它决定什么时候换词 |
| `queued` | 排队等着发的话，每一项是 `{seq, text, own}`；`own` 是 `false` 的是从别处发来的 |
| `words` | 核心给的词，和 [`status.words`](../reference/misc.md#statuswords) 的回应相同；拿不到时是 `null`。某一档的 `words` 是空的，表示人没有开着任何词 |
| `elapsed(now)` | 扣掉等人的时间以后，这一轮跑了多少毫秒；`now` 不写时是现在 |

例如，在输入框上面写一行「已用 12 秒 · 思考中」：

```js
export function apply(ctx) {
  const line = document.createElement('div');
  let timer = 0;
  const draw = (s) => {
    const tier = s?.words?.tiers.filter((t) => t.after * 1000 <= s.elapsed()).pop();
    const word = tier?.words[0] ?? '';
    line.textContent = s ? `已用 ${Math.floor(s.elapsed() / 1000)} 秒 ${word ? '· ' + word : ''}` : '';
  };
  ctx.on('status.changed', (s) => {
    clearInterval(timer);
    draw(s);
    if (s) timer = setInterval(() => draw(s), 1000);
  });
  ctx.effect(() => () => clearInterval(timer));
  ctx.slots.mount('composer.above', { id: `${ctx.id}/status`, order: 20, render: () => line });
}
```

## 能挂的位置

挂载位（slot）是页面上留给网页包挂东西的位置。大部分位置是“一串”：每一项写 `{id, order, render}`，`id` 在这个位置里不能重复，`order` 越小越靠前，`render()` 交回一个 DOM 节点。

| 位置 | 在哪 | 挂什么 |
|---|---|---|
| `side.cards` | 右侧边栏 | 一张卡，见下一节。 |
| `stage.tools` | 对话区右上角那一排 | 一个按钮，例如打开你自己的面板。 |
| `stage.home` | 新会话的首页，输入框下面 | 一块内容。 |
| `composer.above` | 输入框上面 | 一块常驻的内容，出厂的待办就挂在这里。 |
| `composer.float` | 浮在输入框上方的浮层 | 一个弹出的面板。 |
| `composer.bar` | 输入框里下面一排的左边 | 一个按钮，出厂的附件按钮在这里。 |
| `composer.send_side` | 发送按钮左边 | 一个按钮，出厂的语音按钮在这里。 |
| `composer.footer` | 输入框下面那一行的中间 | 一小段内容。 |
| `composer.status` | 输入框下面那一行的右边，用量前面 | 一小段字。 |
| `stage.right` | 对话区右边贴边的一列 | 一列窄的内容。 |
| `sidebar.more` | 左栏 `更多` 菜单 | 菜单里的一项：挂的是数据 `{id, label, icon, run}`，左栏统一画成菜单项，点了调用 `run()`。 |

换配色方案、主题、吉祥物、左上角头像那一块用的是另外几个位置，见 [写主题和外观](themes.md)。

### 右侧边栏的卡

右侧边栏是一列卡片：出厂的待办、后台任务、文件修改、展示文件，和扩展挂上来的卡排在同一列。人在设置页 `软件包` → `右侧边栏` 的 `卡片` 里可以拖动排列先后、关掉某一张、修改每张最多显示几行。卡片的外壳（底色、圆角、阴影、钉住的标题行、最大高度、卡内滚动）由右侧边栏画，你只负责卡里的内容。

挂一张卡：

```js
ctx.slots.mount('side.cards', {
  id: `${ctx.id}/clock`,   // 卡的编号，设置页按它记住先后和开关
  order: 100,              // 人没有排过时的先后，出厂的四张是 20～50
  name: '世界时钟',         // 设置页列表里显示的名字
  icon: 'clock',           // 设置页名字前面的图标（Lucide 图标名）
  render(card) {
    // 用 card 画这张卡；交回的函数在卡被拿下时调用
    return () => {};
  },
});
```

卡的编号推荐写成 `<软件包编号>/<名字>`，这样不会和别的包撞名；同一个编号只会出现一张卡。另外两格可以不写：`keep`（窗口太矮、放不下时这张卡至少保留几行，默认 3）和 `shrink`（放不下时谁先缩小，数越大越先缩，默认 4，写 `0` 表示不缩）。

`render(card)` 只调用一次，`card` 有这些方法：

| 方法 | 作用 |
|---|---|
| `card.title(字)` | 标题行的标题。 |
| `card.icon(名字)` | 标题前面的图标（Lucide 图标名），传 `null` 去掉。 |
| `card.head(...节点)` | 标题后面的内容，例如暗色的计数。放在 `card.gap()` 后面的节点会靠右。 |
| `card.body(...节点)` | 卡里的内容，每次调用会整块换掉。 |
| `card.show(真假)` | 有没有东西可显示：传 `false` 时整张卡收起，传 `true` 时展开。 |
| `card.size(行数)` | 现在内容有几行（一行按 30 像素算），窗口太矮时右侧边栏按它决定缩到哪里。 |
| `card.maxRows()` | 人在设置里给这张卡设的最多显示几行。 |
| `card.fold()` | 让标题可以点击收起、展开，收起与否记在这个浏览器里。 |
| `card.ping()` | 告诉右侧边栏有新东西要人看：如果右侧边栏关着，右上角的开关上会出现一个小圆点。 |
| `card.el` | 整张卡的节点。 |

右侧边栏的自动打开和提醒规则：

- 窗口够宽时，一个会话里第一次出现后台任务、待办或者扩展的卡，右侧边栏会自动打开；人关掉以后，这个会话不会再自动打开。所以，**没有内容时请调用 `card.show(false)`**，不要挂一张空卡。
- 内容有变化、值得人看一眼时调用 `card.ping()`。不要在每次刷新时都调用，否则提醒点会一直亮着。

## 写样式

样式文件写在 `styles` 里，网页界面加载这个包时一起加载。为了让你的内容跟着浅色、深色和人选的外观一起变，**颜色、圆角、字体一律用下面的 CSS 变量，不要写死颜色值。**

颜色：

| 变量 | 用在哪 |
|---|---|
| `--surface` | 页面的底色。 |
| `--sidebar-bg` | 左栏、右侧边栏的底色。 |
| `--surface-1` | 浮起来的东西：卡片、输入框。 |
| `--surface-2` | 悬停时的底色，也是普通按钮的底色。 |
| `--surface-3` | 选中、按下时的底色。 |
| `--text` | 正文的字。 |
| `--text-soft` | 次要的字。 |
| `--text-faint` | 最淡的字：说明、计数、占位。 |
| `--line`、`--line-strong` | 细线、分隔线。 |
| `--accent`、`--accent-soft` | 强调色和它的浅底；`--on-primary` 是强调色上面的字。 |
| `--t-good`、`--t-warn`、`--t-error` | 好、需要留意、出错的颜色。 |
| `--danger` | 危险操作（删除）的颜色。 |
| `--card-shadow`、`--float-shadow` | 贴在页面上的卡片的阴影、浮层的阴影。 |
| `--link` | 链接。 |
| `--code-bg`、`--code-ink` | 代码的底色和字色。 |

形状和字体：

| 变量 | 用在哪 |
|---|---|
| `--r-6`、`--r-8`、`--r-12` | 圆角（会跟着主题的圆润程度变化）；`--r-round` 是圆形，`--r-pill` 是胶囊形。 |
| `--font-ui`、`--font-mono` | 界面的字体、等宽字体。 |
| `--text-scale`、`--space` | 字号、间距的缩放，写尺寸时乘上它们，例如 `font-size: calc(13px * var(--text-scale))`。 |

网页界面的配色遵守一条深度规则，你的内容也照这样做，看起来才会统一：

- 能点、能选的东西平常不铺底色，和它所在的面同色；悬停时铺 `--surface-2`，选中或按下时铺 `--surface-3`。
- 按钮平常铺 `--surface-2`，悬停铺 `--surface-3`；主要按钮用 `--accent`。
- 控件不画描边，靠底色和阴影区分。

> 类名请加上你自己的前缀（例如 `.worldclock-…`），避免和出厂的样式撞名。

## 出错时

网页界面会把每个网页包的错误隔离开，一个包出错不影响别的包：

- 如果网页包加载不起来（拿不到文件、`manifest.json` 不是 JSON 对象、`index.js` 没有导出 `apply`、`apply` 抛出异常），这个包会被标记为故障，设置页 `软件包` 里这一项会写出原因。
- 如果某一项在画的时候抛出异常，那一格会显示 `此区块出错（<包编号>：<原因>）`；右侧边栏的卡显示 `这张卡出错了（<包编号>）：<原因>`。其他内容照常显示。
- 详细的错误信息在浏览器的开发者工具控制台里。

## 例子：右侧边栏里的世界时钟

下面写一个只带网页包的软件包，在右侧边栏挂一张 `世界时钟` 卡：卡里用格子显示三个城市的时间，点一下格子在 12 小时制和 24 小时制之间切换。它不需要核心那边的程序。

1. 建立目录：

   ```text
   worldclock/
   ├── package.toml
   └── web/
       ├── manifest.json
       ├── index.js
       └── style.css
   ```

2. 写 `package.toml`：

   ```toml
   [package]
   version = "0.1.0"
   name = { zh = "世界时钟", en = "World clock" }
   summary = { zh = "在右侧边栏显示几个城市的时间", en = "Shows the time in a few cities in the right sidebar" }

   [web]
   dir = "web"
   ```

3. 写 `web/manifest.json`：

   ```json
   {
     "name": { "zh": "世界时钟", "en": "World clock" },
     "inject": ["slots", "storage"],
     "styles": ["style.css"],
     "text": {
       "zh": { "title": "世界时钟", "toggle": "点一下切换 12、24 小时制", "city": { "shanghai": "上海", "london": "伦敦", "new_york": "纽约" } },
       "en": { "title": "World clock", "toggle": "Click to switch between 12- and 24-hour time", "city": { "shanghai": "Shanghai", "london": "London", "new_york": "New York" } }
     }
   }
   ```

4. 写 `web/index.js`：

   ```js
   // 想显示的城市：名字在 manifest.json 的 text 里，时区是 IANA 的写法
   const CITIES = [
     { key: 'shanghai', zone: 'Asia/Shanghai' },
     { key: 'london', zone: 'Europe/London' },
     { key: 'new_york', zone: 'America/New_York' },
   ];

   export function apply(ctx) {
     let hour12 = ctx.storage.get('worldclock.hour12', false);

     ctx.slots.mount('side.cards', {
       id: `${ctx.id}/clock`,
       order: 100,
       name: ctx.text('title'),
       icon: 'clock',
       render(card) {
         card.title(ctx.text('title'));
         card.icon('clock');
         card.fold();

         const grid = document.createElement('div');
         grid.className = 'worldclock-grid';
         card.body(grid);
         card.show(true);

         const draw = () => {
           const now = new Date();
           grid.replaceChildren(...CITIES.map((city) => {
             const cell = document.createElement('button');
             cell.type = 'button';
             cell.className = 'worldclock-cell';
             cell.title = ctx.text('toggle');
             cell.onclick = () => {
               hour12 = !hour12;
               ctx.storage.set('worldclock.hour12', hour12);
               draw();
             };
             const label = document.createElement('span');
             label.className = 'worldclock-label';
             label.textContent = ctx.text(`city.${city.key}`);
             const time = document.createElement('span');
             time.className = 'worldclock-time';
             time.textContent = now.toLocaleTimeString(undefined, { timeZone: city.zone, hour: '2-digit', minute: '2-digit', hour12 });
             cell.append(label, time);
             return cell;
           }));
           // 告诉右侧边栏内容大约几行：三格最多排成两排，一排格子约占两行
           card.size(4);
         };

         draw();
         const timer = setInterval(draw, 30_000);
         return () => clearInterval(timer);
       },
     });
   }
   ```

5. 写 `web/style.css`：

   ```css
   .worldclock-grid {
     display: grid;
     grid-template-columns: repeat(auto-fill, minmax(96px, 1fr));
     gap: calc(6px * var(--space));
     padding: 2px calc(10px * var(--space)) calc(6px * var(--space));
   }
   .worldclock-cell {
     display: flex;
     flex-direction: column;
     gap: 1px;
     padding: calc(8px * var(--space)) calc(10px * var(--space));
     border: 0;
     border-radius: var(--r-8);
     background: var(--surface);
     color: var(--text);
     font: inherit;
     text-align: left;
     cursor: pointer;
   }
   .worldclock-cell:hover { background: var(--surface-2); }
   .worldclock-cell:active { background: var(--surface-3); }
   .worldclock-label { color: var(--text-faint); font-size: calc(12px * var(--text-scale)); }
   .worldclock-time { font-size: calc(15px * var(--text-scale)); font-weight: 600; font-variant-numeric: tabular-nums; }
   ```

6. 安装并检查：

   ```bash
   miyu pkg install ./worldclock
   miyu check                 # 检查清单和网页目录有没有写错
   ```

   打开网页界面，右侧边栏里会出现 `世界时钟` 卡。在设置页 `软件包` → `右侧边栏` 的 `卡片` 里可以把它拖到别的位置，或者关掉。

> 这个例子只用了浏览器自带的 DOM 写法，没有依赖网页界面内部的工具函数，所以网页界面升级以后仍然可以使用。
