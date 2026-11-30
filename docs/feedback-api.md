# 意见反馈 API（commerce-hub）

密笺桌面端「意见反馈」与官网 `/memo/support` 共用 commerce-hub 公开反馈接口。本仓只实现客户端；hub 在 sibling 仓 `commerce-hub` 实现入库与后台。

基址与 [`crates/mijian-app/src/commercial.rs`](../crates/mijian-app/src/commercial.rs) 的 `PUBLIC_BASE` / `FEEDBACK_URL` 对齐（默认 `http://127.0.0.1:8080`）。

## 提交反馈

`POST /api/v1/feedback`

请求 JSON：

```json
{
  "product": "memo",
  "kind": "bug",
  "os": "windows",
  "contact": "可选邮箱/微信",
  "body": "问题或建议正文",
  "app_version": "0.3.0"
}
```

| 字段 | 说明 |
|------|------|
| `product` | 必填：`memo` / `lumen` / `ime`（桌面端固定 `memo`） |
| `kind` | 可选，缺省 `other`；白名单 `bug` / `idea` / `other` |
| `os` | 可选：`windows` / `macos` / `linux` |
| `contact` | 可选，最长 200 字 |
| `body` | 必填，最长 4000 字 |
| `app_version` | 可选，最长 64 字 |

成功：`200 OK`

```json
{
  "id": 1,
  "status": "ok"
}
```

客户端不维护工单列表；后台在 commerce-hub 管理面板「反馈」页查看，可按产品筛选。

## 错误

非 2xx 时响应体多为 JSON `{ "error": "…" }`；客户端将状态或 `error` 展示给用户。
