# 제재 처리 정책 문구 초안

[설계23 이용자 제한 안내](../design/23-operator-console.md#제재와-기록-관리-fr21)와 [ADR0112](../adr/0112-operator-console-scope-and-enforcement.md)에 따라, 운영 환경에서 제재 명령을 켜기 전에 개인정보 처리방침과 이용약관에 넣을 문구의 **초안**이다. 법률 검토를 거치지 않았다. 운영자가 검토하고 고친 뒤 8언어로 옮겨 공개 설정에 반영한다.

## 반영 방법

1. 아래 한국어·영어 초안을 법률 검토한다. 보존 기간·처리 근거·이의 제기 기한은 검토 결과로 확정한다.
2. 확정한 문구를 8언어(en·ko·ja·zh-CN·es·pt-BR·de·fr)로 옮긴다. 영어를 기준으로 하고 각 언어 검토를 받는다.
3. 운영자 환경의 `public-site.json`에서 언어마다 `policies.<언어>.privacy`와 `policies.<언어>.terms`에 절 하나씩(`heading`·`body`)을 더하고, `revision`과 `effectiveDate`를 새 값으로 바꾼다.
4. 웹 이미지를 다시 만들어 배포하고, 8언어 `/privacy`·`/terms` 화면에서 새 절을 확인한다.
5. 그 뒤에 [제재 명령 켜기](container-deployment.md#제재-명령-켜기)를 따른다.

신고 처리(P5)의 절은 아래 [신고](#개인정보-처리방침--신고-처리-한국어) 부분이다(#306). 신고 접수도 같은 `LIAR_OPS_COMMANDS=enabled`로 열리므로 제재 절과 함께 반영한다.

## 개인정보 처리방침 — 이용 제한 처리 (한국어)

**제목**: 이용 규칙 위반 대응

**본문**:

서비스는 이용 규칙 위반에 대응하고 공개 순위를 공정하게 유지하기 위해 다음 정보를 처리합니다.

- 처리 항목: 내부 계정 식별자, 조치 당시의 게임 닉네임, 조치 종류(닉네임 초기화·이용 정지·순위 제외·공식 데일리 기록 무효화), 사유 코드(부적절한 닉네임·부적절한 방 이름·부적절한 플레이·부정행위 의심), 시작·종료·해제 시각, 조치를 처리한 운영자의 내부 식별자와 운영 메모
- 운영자의 신원과 운영 메모는 이용자 화면에 표시하지 않으며 내부 감사 목적에만 씁니다.
- 처리 근거: 이용약관에 따른 서비스 제공과 운영(법률 검토 후 확정)
- 보존 기간: 조치가 끝나거나 해제된 날부터 1년. 영구 조치는 해제 전까지 보존하고 해제 뒤 1년. 계정을 삭제하면 함께 삭제합니다. 운영 감사 기록은 1년 보존합니다.
- 제3자 제공·국외 이전: 없음
- 이용자는 이용 제한 안내 화면에서 조치 종류·종료 시각·사유를 확인할 수 있고, 이의가 있으면 아래 문의처로 알릴 수 있습니다.

## 이용약관 — 이용 제한 (한국어)

**제목**: 이용 제한

**본문**:

다음 행위가 확인되면 서비스는 이용을 제한할 수 있습니다: 다른 사람에게 불쾌감을 주는 닉네임이나 방 이름 사용, 게임 진행을 방해하는 플레이, 부정한 방법으로 결과나 기록을 얻으려는 행위.

제한의 종류는 다음과 같습니다.

- 닉네임 초기화: 닉네임을 지우고 다음 온라인 이용 전에 새로 정하게 합니다.
- 이용 정지: 1일·3일·7일·30일 또는 해제 전까지 온라인 대전(빠른 대전·친구 방·다인 방)과 공식 데일리 참여·제출을 막습니다. 이미 진행 중인 판은 끝까지 진행합니다.
- 순위 제외: 정해진 기간 또는 해제 전까지 공개 데일리 순위에 기록을 표시하지 않습니다.
- 공식 데일리 기록 무효화: 해당 기록을 공개 순위에서 뺍니다. 기록 자체는 보존 기간 동안 남으며 복원될 수 있습니다.

제한 중에도 로컬 연습·튜토리얼·내 정보·동의 변경·로그아웃·계정 삭제는 계속 이용할 수 있습니다. 제한된 기능을 쓰려고 하면 화면에 제한 종류·종료 시각·사유를 안내합니다. 해제 전까지 계속되는 정지는 운영 책임자만 결정하고 해제합니다.

이의가 있으면 이 약관의 문의처로 계정 닉네임과 제한을 확인한 시각을 알려 주세요. 검토 후 결과를 회신하며, 잘못된 조치는 해제하거나 기록을 복원합니다(회신 기한은 법률 검토 후 확정).

## Privacy policy — handling restrictions (English)

**Heading**: Responding to rule violations

**Body**:

To respond to violations of the rules and keep the public rankings fair, the service processes the following information.

- Items: internal account identifier, the game nickname at the time of the measure, the kind of measure (nickname reset, play suspension, ranking exclusion, invalidation of an official daily record), the reason code (offensive nickname, offensive room name, abusive play, suspected cheating), start, end and lift times, and the internal identifier and note of the operator who handled it
- Operator identities and notes are never shown to players and are used only for internal auditing.
- Legal basis: providing and operating the service under the Terms (to be confirmed after legal review)
- Retention: one year from the day a measure ends or is lifted. A measure without an end is kept until it is lifted and for one year after. Deleting the account deletes these records with it. Operator audit records are kept for one year.
- Sharing with third parties or transfer abroad: none
- Players can see the kind, end time and reason of a measure on the restriction notice, and can contact us at the address below if they disagree.

## Terms — restrictions (English)

**Heading**: Restrictions

**Body**:

The service may restrict use when it finds the following: a nickname or room name that offends others, play that disrupts a game, or an attempt to obtain results or records by unfair means.

The restrictions are:

- Nickname reset: the nickname is cleared and a new one is chosen before playing online again.
- Play suspension: for 1, 3, 7 or 30 days, or until lifted, online matches (quick match, friend rooms, group rooms) and taking part in or submitting the official daily are blocked. A game already in progress is played to the end.
- Ranking exclusion: for a set period or until lifted, records are not shown in the public daily rankings.
- Invalidating an official daily record: the record is taken out of the public rankings. The record itself is kept for its retention period and can be restored.

During a restriction, local practice, the tutorial, My info, consent settings, signing out and deleting the account remain available. When a restricted feature is used, the screen shows the kind of restriction, its end time and the reason. A suspension without an end is decided and lifted only by the person responsible for operations.

If you disagree, contact us at the address in these Terms with your nickname and the time you saw the restriction. We will review it and reply, and lift a measure or restore a record that was applied in error (the reply period will be confirmed after legal review).

## 개인정보 처리방침 — 신고 처리 (한국어)

**제목**: 이용자 신고

**본문**:

다른 이용자를 신고하면 서비스는 운영자가 확인하고 조치하기 위해 다음 정보를 처리합니다.

- 처리 항목: 신고한 사람과 신고된 사람의 내부 계정 식별자, 신고한 매치 또는 방의 내부 식별자, 사유 코드(부적절한 닉네임·부적절한 방 이름·부적절한 플레이·부정행위 의심), 닉네임이나 방 이름을 신고한 경우 그때 화면에 보이던 닉네임 또는 방 이름, 신고 시각, 처리 상태와 처리한 운영자의 내부 식별자
- 신고자는 자유롭게 글을 쓰지 않으며, 서비스는 신고자에게 처리 결과나 신고된 사람의 정보를 알리지 않습니다. 신고된 사람에게도 누가 신고했는지 알리지 않습니다.
- 처리 근거: 이용약관에 따른 서비스 제공과 운영(법률 검토 후 확정)
- 보존 기간: 신고한 날부터 90일. 신고한 사람이나 신고된 사람이 계정을 삭제하면 함께 삭제합니다.
- 제3자 제공·국외 이전: 없음

## 이용약관 — 신고 (한국어)

**제목**: 신고

**본문**:

최근 24시간 안에 함께 플레이한 상대나 지금 같은 다인전 방에 있는 사람을 정해진 사유로 신고할 수 있습니다. 같은 상대를 같은 매치나 방에서 다시 신고하면 한 건으로 합치며, 한 사람이 하루에 새로 할 수 있는 신고는 10건입니다. 신고 수만으로 자동으로 이용을 제한하지 않고 운영자가 확인한 뒤 결정합니다. 사실과 다른 신고를 반복하면 이용 제한 사유가 될 수 있습니다(법률 검토 후 확정).

## Privacy policy — handling reports (English)

**Heading**: Player reports

**Body**:

When you report another player, the service processes the following information so that operators can review it and act.

- Items: the internal account identifiers of the person reporting and the person reported, the internal identifier of the match or room, the reason code (offensive nickname, offensive room name, abusive play, suspected cheating), for a report about a nickname or room name the nickname or room name shown at that time, the time of the report, its handling status and the internal identifier of the operator who handled it
- Reports carry no free text. The service does not tell the person reporting how a report was handled or anything about the person reported, and does not tell the person reported who reported them.
- Legal basis: providing and operating the service under the Terms (to be confirmed after legal review)
- Retention: 90 days from the report. Deleting the account of either person deletes the report with it.
- Sharing with third parties or transfer abroad: none

## Terms — reports (English)

**Heading**: Reports

**Body**:

You can report someone you played with in the last 24 hours, or someone in the same group room now, for one of the set reasons. Reporting the same person again for the same match or room counts as one report, and each person can make 10 new reports a day. Reports alone never restrict anyone: an operator reviews them and decides. Repeatedly reporting things that are not true may itself lead to a restriction (to be confirmed after legal review).
