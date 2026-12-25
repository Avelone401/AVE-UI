import { Button, Flex, Modal } from "antd";
import { z } from "zod";

import cs from "./index.module.css";
import { useTranslation } from "react-i18next";
import { persistentSignal } from "libs/ui/react/utils/PersistentSignal";

const WelcomeStateSchema = z.object({
  welcomeShown: z.boolean().default(false),
});

const WelcomeState = await persistentSignal("welcomeModal", WelcomeStateSchema.parse({}), WelcomeStateSchema);

export const WelcomeModal = () => {
  const { t } = useTranslation();

  return (
    <Modal
      className={cs.welcome}
      open={!WelcomeState.value.welcomeShown}
      centered
      closable={false}
      title={`🎉 ${t("welcome.title")} 🥳`}
      footer={
        <Flex justify="flex-end">
          <Button
            type="primary"
            onClick={() => {
              WelcomeState.value = { welcomeShown: true };
            }}
          >
            {t("welcome.ok")}
          </Button>
        </Flex>
      }
    >
      <p>{t("welcome.message")}</p>
      <br />
    </Modal>
  );
};
