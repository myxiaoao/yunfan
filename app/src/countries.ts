// The names of places nodes are in. The engine has no list of its own.
const NAMES: Record<string, string> = {
  AE: "阿联酋",
  AR: "阿根廷",
  AU: "澳大利亚",
  BR: "巴西",
  CA: "加拿大",
  CH: "瑞士",
  CN: "中国大陆",
  DE: "德国",
  ES: "西班牙",
  FI: "芬兰",
  FR: "法国",
  GB: "英国",
  HK: "香港",
  ID: "印度尼西亚",
  IE: "爱尔兰",
  IN: "印度",
  IT: "意大利",
  JP: "日本",
  KR: "韩国",
  MO: "澳门",
  MY: "马来西亚",
  NL: "荷兰",
  PH: "菲律宾",
  PL: "波兰",
  RU: "俄罗斯",
  SE: "瑞典",
  SG: "新加坡",
  TH: "泰国",
  TR: "土耳其",
  TW: "台湾",
  UA: "乌克兰",
  US: "美国",
  VN: "越南",
  ZA: "南非",
};

/** The two letters stand for a place without a name here. */
export const countryName = (code: string) => NAMES[code] ?? code;

/** Not drawn where the region of the Mac is mainland China: a crossed box would show. */
const UNDRAWN = "TW";

/** The flag of a country, which the system draws from its two letters; empty for what has none. */
export const flagOf = (code: string) =>
  /^[A-Z]{2}$/.test(code) && code !== UNDRAWN
    ? String.fromCodePoint(...[...code].map((c) => 0x1f1a5 + c.charCodeAt(0)))
    : "";

/** `🇯🇵 日本`. */
export const flaggedName = (code: string) => `${flagOf(code)} ${countryName(code)}`.trim();

/** Cities where servers often are, by country: other countries have cities of the same names. */
const CITIES: Record<string, Record<string, string>> = {
  AE: { Dubai: "迪拜" },
  AU: { Melbourne: "墨尔本", Sydney: "悉尼" },
  BR: { "São Paulo": "圣保罗" },
  CA: { Montréal: "蒙特利尔", Montreal: "蒙特利尔", Toronto: "多伦多", Vancouver: "温哥华" },
  CH: { Zürich: "苏黎世", Zurich: "苏黎世" },
  CN: { Beijing: "北京", Guangzhou: "广州", Hangzhou: "杭州", Shanghai: "上海", Shenzhen: "深圳" },
  DE: { Berlin: "柏林", Düsseldorf: "杜塞尔多夫", Frankfurt: "法兰克福", "Frankfurt am Main": "法兰克福" },
  ES: { Madrid: "马德里" },
  FI: { Helsinki: "赫尔辛基" },
  FR: { Marseille: "马赛", Paris: "巴黎" },
  GB: { London: "伦敦", Manchester: "曼彻斯特" },
  ID: { Jakarta: "雅加达" },
  IE: { Dublin: "都柏林" },
  IN: { Mumbai: "孟买", "New Delhi": "新德里" },
  IT: { Milan: "米兰", Rome: "罗马" },
  JP: { Osaka: "大阪", Tokyo: "东京" },
  KR: { Busan: "釜山", Chuncheon: "春川", Incheon: "仁川", Seoul: "首尔" },
  MY: { "Kuala Lumpur": "吉隆坡" },
  NL: { Amsterdam: "阿姆斯特丹" },
  PH: { Manila: "马尼拉" },
  PL: { Warsaw: "华沙" },
  RU: { Moscow: "莫斯科", "Saint Petersburg": "圣彼得堡" },
  SE: { Stockholm: "斯德哥尔摩" },
  TH: { Bangkok: "曼谷" },
  TR: { Istanbul: "伊斯坦布尔" },
  TW: { Kaohsiung: "高雄", Taichung: "台中", Taipei: "台北" },
  US: {
    Ashburn: "阿什本",
    Atlanta: "亚特兰大",
    Chicago: "芝加哥",
    Dallas: "达拉斯",
    Denver: "丹佛",
    "Las Vegas": "拉斯维加斯",
    "Los Angeles": "洛杉矶",
    Miami: "迈阿密",
    "New York": "纽约",
    "New York City": "纽约",
    Phoenix: "凤凰城",
    Portland: "波特兰",
    "San Francisco": "旧金山",
    "San Jose": "圣何塞",
    "Santa Clara": "圣克拉拉",
    Seattle: "西雅图",
  },
  VN: { Hanoi: "河内", "Ho Chi Minh City": "胡志明市" },
  ZA: { Johannesburg: "约翰内斯堡" },
};

/** One without a name here keeps the one it has. */
export const cityName = (country: string, city: string) => CITIES[country]?.[city] ?? city;
